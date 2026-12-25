use serde::Serialize;

/// A picture that a camera took and the controller keeps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CameraImage {
    pub id: String,
    pub timestamp: String,
    /// The scenario that asked for it, if there was one.
    pub description: Option<String>,
    /// The picture as a `data:` address, since an `<img>` cannot log in. None if the controller has
    /// the entry but not the picture.
    pub data: Option<String>,
}
