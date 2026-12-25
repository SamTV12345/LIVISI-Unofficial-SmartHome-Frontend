use crate::api_lib::{ApiError, accepted, accepted_json};
use crate::client::ShcClient;
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use livisi_home::domain::image::CameraImage;
use serde_json::Value;

/// Far more than a picture of these cameras has.
const MAX_BYTES: usize = 12 * 1024 * 1024;

/// The pictures of the cameras.
#[derive(Clone)]
pub struct Image {
    base_url: String,
    /// The controller's web server, which hands out the files.
    files_url: String,
    client: ShcClient,
}

impl Image {
    pub fn new(client: &ShcClient) -> Self {
        Self {
            base_url: client.url("/data/image"),
            files_url: client.base_url().replace(":8080", ""),
            client: client.clone(),
        }
    }

    /// The pictures of the camera with this capability, small and the newest first.
    pub async fn list(
        &self,
        camera: &str,
        page: u32,
        page_size: u32,
    ) -> Result<Vec<CameraImage>, ApiError> {
        let url = format!(
            "{}/thumbnail?cameraid={}&page={page}&pageSize={page_size}&size=small",
            self.base_url,
            urlencoding::encode(camera)
        );
        let response = self.client.http().get(url).send().await?;
        let answer = accepted_json("Reading the pictures", response).await?;
        let entries = answer.as_array().cloned().unwrap_or_default();
        Ok(futures::future::join_all(entries.iter().map(|entry| self.read(entry, None))).await)
    }

    pub async fn get(&self, id: &str) -> Result<CameraImage, ApiError> {
        let url = format!("{}/{id}/raw", self.base_url);
        let response = self.client.http().get(url).send().await?;
        let answer = accepted_json("Reading the picture", response).await?;
        Ok(self.read(&answer, Some(id)).await)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = format!("{}/{id}", self.base_url);
        let response = self.client.http().delete(url).send().await?;
        accepted("Deleting the picture", response).await?;
        Ok(())
    }

    async fn read(&self, entry: &Value, id: Option<&str>) -> CameraImage {
        let text = |value: &Value| value.as_str().filter(|t| !t.is_empty()).map(str::to_owned);
        // The picture is in the answer or, on a newer controller, lies on its web server.
        let inline = ["raw", "largeThumbnail", "mediumThumbnail", "thumbnail"]
            .iter()
            .find_map(|name| text(&entry[*name]));
        let data = match (inline, text(&entry["imageUrl"])) {
            (Some(base64), _) => Some(format!("data:image/jpeg;base64,{base64}")),
            (None, Some(path)) => self.file(&path).await,
            (None, None) => None,
        };
        CameraImage {
            id: text(&entry["id"])
                .or(id.map(str::to_owned))
                .unwrap_or_default(),
            timestamp: text(&entry["timestamp"]).unwrap_or_default(),
            description: text(&entry["metadata"]["description"]),
            data,
        }
    }

    async fn file(&self, path: &str) -> Option<String> {
        // Only a path: the token of the controller must not go to any other server.
        if !path.starts_with('/') || path.starts_with("//") {
            log::warn!("A picture has an address outside the controller");
            return None;
        }
        let response = self
            .client
            .http()
            .get(format!("{}{path}", self.files_url))
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .inspect_err(|err| log::warn!("Could not fetch a picture: {err}"))
            .ok()?;
        let kind = response.headers().get("content-type")?.to_str().ok()?;
        let kind = ["image/jpeg", "image/png"]
            .into_iter()
            .find(|known| kind.starts_with(known))?;
        if response
            .content_length()
            .is_some_and(|n| n > MAX_BYTES as u64)
        {
            return None;
        }
        let bytes = response.bytes().await.ok()?;
        Some(format!(
            "data:{kind};base64,{}",
            BASE64_STANDARD.encode(&bytes)
        ))
    }
}
