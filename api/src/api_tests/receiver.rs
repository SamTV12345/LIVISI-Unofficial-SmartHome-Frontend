//! A radio receiver as the gateway sees it: a program that knows the key and says what it heard.

use std::time::Duration;

use livisi_radio::frame::whiten;
use livisi_radio::link::{Key, Knock, Link, Message, framed};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::{Gateway, Options, assert_ok};

fn entropy(bytes: &mut [u8]) {
    getrandom::fill(bytes).unwrap();
}

async fn with_receiver() -> (Gateway, u16, Key) {
    let gateway = Gateway::start_with(Options {
        radio_port: Some(0),
        ..Options::default()
    })
    .await;
    let receiver = assert_ok(gateway.get("/receiver").await)["receiver"].clone();
    let key = Key::from_text(receiver["key"].as_str().unwrap()).unwrap();
    let port = receiver["port"].as_u64().unwrap() as u16;
    (gateway, port, key)
}

/// Connects as the board does; `None` when the gateway hangs up.
async fn connect(port: u16, key: &Key) -> Option<(TcpStream, Link)> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let (knock, first) = Knock::new(key, entropy).unwrap();
    stream.write_all(&framed(&first)).await.unwrap();
    let length = stream.read_u16().await.ok()?;
    let mut answer = vec![0; length.into()];
    stream.read_exact(&mut answer).await.ok()?;
    Some((stream, knock.answered(&answer).unwrap()))
}

async fn say(stream: &mut TcpStream, link: &mut Link, message: Message) {
    let sealed = link.seal(&message).unwrap();
    stream.write_all(&framed(&sealed)).await.unwrap();
}

#[tokio::test]
async fn what_the_receiver_hears_can_be_read_in_the_gateway() {
    let (gateway, port, key) = with_receiver().await;
    let (mut stream, mut link) = connect(port, &key).await.unwrap();

    // "hi" with its length and its checksum, as a device sends it, and then something unreadable.
    let mut raw = vec![2, b'h', b'i', 0x37, 0x1D];
    let crc = {
        // CRC-16, 0x8005, all ones at the start
        let mut crc: u16 = 0xFFFF;
        for byte in &raw[..3] {
            crc ^= u16::from(*byte) << 8;
            for _ in 0..8 {
                crc = (crc << 1) ^ if crc & 0x8000 == 0 { 0 } else { 0x8005 };
            }
        }
        crc
    };
    raw[3..].copy_from_slice(&crc.to_be_bytes());
    whiten(&mut raw);
    let start = [0x51, 0x6E, 0x51, 0x6E];
    // The answer to it is in the same recording.
    let raw = [&start[..], &raw, &[0xF7; 11], &start, &raw].concat();
    let heard = |raw: Vec<u8>| Message::Heard {
        age_ms: 0,
        dbm: -64,
        raw,
    };
    say(&mut stream, &mut link, heard(raw)).await;
    say(&mut stream, &mut link, heard(vec![1, 2, 3])).await;
    let alive = Message::Alive {
        uptime_s: 10,
        strongest_dbm: -58,
        lost: 1,
    };
    say(&mut stream, &mut link, alive).await;

    let answer = gateway
        .eventually("/receiver", |answer| {
            answer["receiver"]["board"]["strongestDbm"] == json!(-58)
        })
        .await;
    let receiver = &answer["receiver"];
    assert_eq!(receiver["board"]["lost"], 1);
    assert_eq!(receiver["packets"][0]["raw"], "010203");
    assert_eq!(receiver["packets"][0]["content"], json!(null));
    assert_eq!(receiver["packets"][1]["content"], "6869");
    assert_eq!(receiver["packets"][1]["dbm"], json!(null));
    assert_eq!(receiver["packets"][2]["content"], "6869");
    assert_eq!(receiver["packets"][2]["dbm"], -64);

    drop(stream);
    let gone = gateway
        .eventually("/receiver", |answer| answer["receiver"]["board"].is_null())
        .await;
    // What was heard stays.
    assert_eq!(gone["receiver"]["packets"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn nobody_without_the_key_gets_in() {
    let (gateway, port, _) = with_receiver().await;
    assert!(connect(port, &Key::generate(entropy)).await.is_none());

    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    stream.write_all(b"GET / HTTP/1.1\r\n\r\n").await.unwrap();
    let mut answer = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut answer))
        .await
        .expect("the gateway hangs up");
    assert!(answer.is_empty());
    let answer = assert_ok(gateway.get("/receiver").await);
    assert!(answer["receiver"]["board"].is_null());
}

#[tokio::test]
async fn the_key_stays_the_same_after_a_restart() {
    let (gateway, _, key) = with_receiver().await;
    let again = Gateway::start_with(Options {
        radio_port: Some(0),
        schema: Some(gateway.schema.clone()),
        ..Options::default()
    })
    .await;
    let receiver = assert_ok(again.get("/receiver").await);
    assert_eq!(receiver["receiver"]["key"], key.to_text());
}

#[tokio::test]
async fn without_a_port_there_is_no_receiver() {
    let gateway = Gateway::start().await;
    let answer = assert_ok(gateway.get("/receiver").await);
    assert_eq!(answer, json!({"receiver": null}));
}
