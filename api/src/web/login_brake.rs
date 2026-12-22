//! Slows down whoever tries passwords. After [`ALLOWED`] different wrong logins within [`WINDOW`]
//! a client is turned away without looking at what it sends, so a right guess stays unnoticed too.

use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use axum::http::HeaderMap;
use tokio::time::Instant;

const ALLOWED: usize = 10;
const WINDOW: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refused {
    Wrong,
    /// Too many wrong ones; worth another try after this time.
    TooMany(Duration),
}

struct WrongLogin {
    at: Instant,
    /// A page with an old password sends it many times over. That is one guess, not many.
    login: u64,
}

#[derive(Default)]
pub(crate) struct LoginBrake {
    wrong: Mutex<HashMap<IpAddr, Vec<WrongLogin>>>,
    hasher: RandomState,
}

impl LoginBrake {
    /// Whether `login` may pass; `is_right` is only asked while the client is not turned away.
    pub(crate) fn check(
        &self,
        client: IpAddr,
        login: (&str, &str),
        is_right: impl FnOnce() -> bool,
    ) -> Result<(), Refused> {
        // Held to the end, so that logins sent at the same time are counted one by one.
        let mut wrong = self.wrong.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        wrong.retain(|_, logins| {
            logins.retain(|login| now - login.at < WINDOW);
            !logins.is_empty()
        });
        if let Some(logins) = wrong.get(&client)
            && logins.len() >= ALLOWED
        {
            return Err(Refused::TooMany(WINDOW - (now - logins[0].at)));
        }
        if is_right() {
            return Ok(());
        }
        let login = self.hasher.hash_one(login);
        let logins = wrong.entry(client).or_default();
        if logins.iter().all(|known| known.login != login) {
            logins.push(WrongLogin { at: now, login });
        }
        Err(Refused::Wrong)
    }
}

/// Who sent a request. Behind a reverse proxy that is the last address in `X-Forwarded-For`, which
/// the proxy itself put there. The header is only believed when it comes from the own network;
/// from anywhere else it could be made up for each attempt.
pub(crate) fn client_of(headers: &HeaderMap, peer: SocketAddr) -> IpAddr {
    let peer = peer.ip().to_canonical();
    let forwarded = headers
        .get_all("x-forwarded-for")
        .iter()
        .next_back()
        .and_then(|value| value.to_str().ok()?.rsplit(',').next()?.trim().parse().ok())
        .filter(|_| is_own_network(peer));
    match forwarded.unwrap_or(peer).to_canonical() {
        // One connection gets a whole /64 network, so its addresses count as one client.
        IpAddr::V6(address) => {
            IpAddr::V6(Ipv6Addr::from_bits(address.to_bits() & (u128::MAX << 64)))
        }
        address => address,
    }
}

fn is_own_network(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => address.is_loopback() || address.is_private(),
        IpAddr::V6(address) => {
            address.is_loopback() || address.is_unique_local() || address.is_unicast_link_local()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALICE: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(203, 0, 113, 1));
    const BOB: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(203, 0, 113, 2));

    fn try_login(brake: &LoginBrake, client: IpAddr, password: &str) -> Result<(), Refused> {
        brake.check(client, ("sam", password), || password == "right")
    }

    #[tokio::test(start_paused = true)]
    async fn after_ten_wrong_logins_even_the_right_one_waits_a_minute() {
        let brake = LoginBrake::default();
        for guess in 0..ALLOWED {
            assert_eq!(
                try_login(&brake, ALICE, &guess.to_string()),
                Err(Refused::Wrong)
            );
        }
        tokio::time::advance(Duration::from_secs(20)).await;
        let wait = Refused::TooMany(Duration::from_secs(40));
        assert_eq!(try_login(&brake, ALICE, "another"), Err(wait));
        assert_eq!(try_login(&brake, ALICE, "right"), Err(wait));
        // Nobody else has to wait.
        assert_eq!(try_login(&brake, BOB, "right"), Ok(()));

        tokio::time::advance(Duration::from_secs(40)).await;
        assert_eq!(try_login(&brake, ALICE, "right"), Ok(()));
    }

    #[test]
    fn the_same_old_password_over_and_over_does_not_lock_anybody_out() {
        let brake = LoginBrake::default();
        for _ in 0..100 {
            assert_eq!(try_login(&brake, ALICE, "old"), Err(Refused::Wrong));
        }
        assert_eq!(try_login(&brake, ALICE, "right"), Ok(()));
    }

    #[test]
    fn a_forwarded_address_counts_only_when_the_own_network_sends_it() {
        let client = |peer: &str, forwarded: &str| {
            let mut headers = HeaderMap::new();
            if !forwarded.is_empty() {
                headers.insert("x-forwarded-for", forwarded.parse().unwrap());
            }
            client_of(&headers, SocketAddr::new(peer.parse().unwrap(), 1)).to_string()
        };
        assert_eq!(client("10.42.0.7", "203.0.113.1"), "203.0.113.1");
        assert_eq!(client("::ffff:10.42.0.7", "203.0.113.1"), "203.0.113.1");
        // The first entry is what the client claims, the last one what the proxy saw.
        assert_eq!(client("10.42.0.7", "1.2.3.4, 203.0.113.1"), "203.0.113.1");
        assert_eq!(client("203.0.113.9", "1.2.3.4"), "203.0.113.9");
        assert_eq!(client("10.42.0.7", ""), "10.42.0.7");
        assert_eq!(client("10.42.0.7", "nonsense"), "10.42.0.7");
        assert_eq!(client("2001:db8::1", ""), client("2001:db8::ffff:2", ""));
    }
}
