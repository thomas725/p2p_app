use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareIdParams {
    pub share_id: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IsShareOwnerParams {
    pub owner_user_id: String,
    #[serde(default)]
    pub own_user_id: Option<String>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharePublicWriteLabelParams {
    pub public_write: bool,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareKindLabelParams {
    pub kind: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareModeLabelParams {
    pub mode: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareLocalRootLabelParams {
    #[serde(default)]
    pub local_root: Option<String>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareListMetaParams {
    pub kind: String,
    pub revision: u64,
    pub has_local_root: bool,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebCreateShareParams {
    pub name: String,
    pub kind: String,
    pub public_write: bool,
    #[serde(default)]
    pub local_root: Option<String>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareVisibilityParams {
    pub share_id: String,
    pub kind: String,
    pub public_write: bool,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareGrantParams {
    pub share_id: String,
    pub user_id: String,
    #[serde(default)]
    pub mode: Option<String>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebReviseShareManifestForDeletionParams {
    pub share_id: String,
    pub removed_paths: Vec<String>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebRenameShareManifestEntryParams {
    pub share_id: String,
    pub old_path: String,
    pub new_path: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveShareManifestParams {
    pub share_id: String,
    pub manifest: crate::shares_json::ShareManifestJson,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptShareOfferParams {
    pub offer: crate::shares_json::ShareOfferJson,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeDiscoveredShareRowsParams {
    pub rows: Vec<crate::shares_json::DiscoveredShareJson>,
    pub peer_id: String,
    pub offer: crate::shares_json::ShareOfferJson,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotShareParams {
    pub root: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddFilesToShareParams {
    pub share_id: String,
    pub paths: Vec<String>,
    #[serde(default)]
    pub allow_symlinks: bool,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddUploadedFileToShareParams {
    pub share_id: String,
    pub file_id: String,
    pub path: String,
    #[serde(default)]
    pub mime: Option<String>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestShareManifestParams {
    pub peer_id: String,
    pub share_id: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishShareSnapshotParams {
    pub peer_id: String,
    pub base_revision: i64,
    pub manifest: crate::shares_json::ShareManifestJson,
}
