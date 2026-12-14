//! The interface language over HTTP: `ui.language` is stored with the theme, a write that omits it
//! keeps the stored language, an unknown or `null` value is refused, and a stored file without the
//! field reads as `system`. Only HTTP is used; the stored file is checked as bytes and JSON.

use std::error::Error;
use std::sync::Arc;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use chemifree_api::{ApiState, LocalApplication, SESSION_HEADER, router};
use chemifree_application::DataRegistry;
use chemifree_providers::{FileDocumentRepository, FilePreferenceStore, LocalCapabilities};
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;

type TestResult = Result<(), Box<dyn Error>>;

const PORT: u16 = 3999;
const HOST: &str = "127.0.0.1:3999";
const WEB: &str = "http://127.0.0.1:5173";
const TOKEN: &str = "test-token";

struct Api {
    router: Router,
    data: TempDir,
}

fn api() -> Result<Api, Box<dyn Error>> {
    let data = tempfile::tempdir()?;
    let repository = FileDocumentRepository::new(data.path());
    let application = LocalApplication::new(LocalCapabilities, repository)
        .with_preferences(FilePreferenceStore::new(data.path()))
        .with_data_registry(DataRegistry::not_configured());
    let state = ApiState::new(application, TOKEN.into(), PORT, &[WEB.into()])?;
    Ok(Api {
        router: router(Arc::new(state)),
        data,
    })
}

impl Api {
    async fn send(&self, request: Request<Body>) -> Result<(StatusCode, Value), Box<dyn Error>> {
        let response = self.router.clone().oneshot(request).await?;
        let status = response.status();
        assert!(
            response
                .headers()
                .get("access-control-allow-origin")
                .is_none(),
            "no CORS grants"
        );
        let body = to_bytes(response.into_body(), 1 << 20).await?;
        let value = if body.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&body)?
        };
        Ok((status, value))
    }

    async fn get(&self, uri: &str) -> Result<(StatusCode, Value), Box<dyn Error>> {
        self.send(Request::get(uri).header("host", HOST).body(Body::empty())?)
            .await
    }

    /// A same-origin browser write through the development proxy.
    async fn post(&self, uri: &str, body: Value) -> Result<(StatusCode, Value), Box<dyn Error>> {
        self.send(write(uri).body(Body::from(body.to_string()))?)
            .await
    }

    async fn put(&self, uri: &str, body: Value) -> Result<(StatusCode, Value), Box<dyn Error>> {
        self.send(
            write(uri)
                .method("PUT")
                .body(Body::from(body.to_string()))?,
        )
        .await
    }
}

fn write(uri: &str) -> axum::http::request::Builder {
    Request::post(uri)
        .header("host", "127.0.0.1:5173")
        .header("origin", WEB)
        .header("sec-fetch-site", "same-origin")
        .header("content-type", "application/json")
        .header(SESSION_HEADER, TOKEN)
}

/// The stored preferences file, byte for byte.
fn stored_file(api: &Api) -> Result<Vec<u8>, Box<dyn Error>> {
    Ok(std::fs::read(api.data.path().join("preferences.json"))?)
}

/// Writes `ui` at `expected_revision` with empty `new_documents`, and returns the reply. The write
/// must be accepted.
async fn write_ui(
    api: &Api,
    request_id: &str,
    expected_revision: u64,
    ui: Value,
) -> Result<Value, Box<dyn Error>> {
    let (status, body) = api
        .put(
            "/api/v1/preferences",
            json!({"request_id": request_id, "expected_revision": expected_revision,
                "ui": ui, "new_documents": {}}),
        )
        .await?;
    assert_eq!(
        status,
        StatusCode::OK,
        "write {request_id} was refused: {body}"
    );
    Ok(body)
}

#[tokio::test]
async fn a_new_data_directory_reports_both_ui_preferences_as_system() -> TestResult {
    let api = api()?;
    let (status, body) = api.get("/api/v1/preferences").await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["revision"], 0);
    assert_eq!(body["ui"], json!({"theme": "system", "language": "system"}));
    Ok(())
}

#[tokio::test]
async fn a_language_only_write_is_stored_and_bumps_the_revision() -> TestResult {
    let api = api()?;
    let body = write_ui(&api, "l1", 0, json!({"theme": "system", "language": "ko"})).await?;
    assert_eq!(body["revision"], 1);
    assert_eq!(body["ui"], json!({"theme": "system", "language": "ko"}));
    let (status, body) = api.get("/api/v1/preferences").await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["revision"], 1);
    assert_eq!(body["ui"], json!({"theme": "system", "language": "ko"}));
    Ok(())
}

#[tokio::test]
async fn an_identical_write_keeps_the_revision() -> TestResult {
    let api = api()?;
    write_ui(&api, "l1", 0, json!({"theme": "system", "language": "ko"})).await?;
    let body = write_ui(&api, "l2", 1, json!({"theme": "system", "language": "ko"})).await?;
    assert_eq!(body["revision"], 1);
    assert_eq!(body["ui"], json!({"theme": "system", "language": "ko"}));
    Ok(())
}

#[tokio::test]
async fn a_write_without_a_language_keeps_the_stored_language() -> TestResult {
    let api = api()?;
    write_ui(&api, "l1", 0, json!({"theme": "system", "language": "ko"})).await?;
    // An older client sends only the theme; the stored language must survive the write.
    let (status, body) = api
        .put(
            "/api/v1/preferences",
            json!({"request_id": "l3", "expected_revision": 1,
                "ui": {"theme": "dark"}, "new_documents": {"bond_length_pt": 40}}),
        )
        .await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["revision"], 2);
    assert_eq!(body["ui"], json!({"theme": "dark", "language": "ko"}));
    let (_, body) = api.get("/api/v1/preferences").await?;
    assert_eq!(body["revision"], 2);
    assert_eq!(body["ui"], json!({"theme": "dark", "language": "ko"}));
    Ok(())
}

#[tokio::test]
async fn an_unknown_or_null_language_is_refused_and_stores_nothing() -> TestResult {
    let api = api()?;
    write_ui(&api, "l1", 0, json!({"theme": "system", "language": "ko"})).await?;
    write_ui(&api, "l2", 1, json!({"theme": "dark", "language": "ko"})).await?;
    let stored = stored_file(&api)?;
    let mut outcomes = Vec::new();
    for (label, language) in [
        ("fr", json!("fr")),
        ("null", Value::Null),
        ("KO", json!("KO")),
    ] {
        let (status, body) = api
            .put(
                "/api/v1/preferences",
                json!({"request_id": format!("bad-{label}"), "expected_revision": 2,
                    "ui": {"theme": "light", "language": language}, "new_documents": {}}),
            )
            .await?;
        outcomes.push((label, status, body["code"].clone()));
    }
    assert_eq!(
        outcomes,
        vec![
            (
                "fr",
                StatusCode::UNPROCESSABLE_ENTITY,
                json!("invalid_request")
            ),
            // A null enum value is a JSON shape error, refused like a null theme.
            ("null", StatusCode::BAD_REQUEST, json!("invalid_json")),
            (
                "KO",
                StatusCode::UNPROCESSABLE_ENTITY,
                json!("invalid_request")
            ),
        ],
        "an unknown language is invalid_request and a null one invalid_json"
    );
    assert_eq!(
        stored_file(&api)?,
        stored,
        "refused languages store nothing"
    );
    let (status, body) = api.get("/api/v1/preferences").await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["revision"], 2);
    assert_eq!(body["ui"], json!({"theme": "dark", "language": "ko"}));
    Ok(())
}

#[tokio::test]
async fn a_stale_language_write_is_a_revision_conflict_and_stores_nothing() -> TestResult {
    let api = api()?;
    write_ui(&api, "l1", 0, json!({"theme": "system", "language": "ko"})).await?;
    write_ui(&api, "l2", 1, json!({"theme": "dark", "language": "ko"})).await?;
    let stored = stored_file(&api)?;
    let (status, body) = api
        .put(
            "/api/v1/preferences",
            json!({"request_id": "l9", "expected_revision": 1,
                "ui": {"theme": "dark", "language": "en"}, "new_documents": {}}),
        )
        .await?;
    assert_eq!(
        (
            status,
            body["code"].clone(),
            body["current_revision"].clone()
        ),
        (StatusCode::CONFLICT, json!("revision_conflict"), json!(2))
    );
    assert_eq!(
        stored_file(&api)?,
        stored,
        "a conflicting write stores nothing"
    );
    let (_, body) = api.get("/api/v1/preferences").await?;
    assert_eq!(body["revision"], 2);
    assert_eq!(body["ui"], json!({"theme": "dark", "language": "ko"}));
    Ok(())
}

#[tokio::test]
async fn reset_gives_the_language_system() -> TestResult {
    let api = api()?;
    write_ui(&api, "l1", 0, json!({"theme": "system", "language": "ko"})).await?;
    let (status, body) = api
        .post(
            "/api/v1/preferences/reset",
            json!({"request_id": "r1", "expected_revision": 1}),
        )
        .await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["revision"], 2);
    assert_eq!(body["ui"], json!({"theme": "system", "language": "system"}));
    let (_, body) = api.get("/api/v1/preferences").await?;
    assert_eq!(body["revision"], 2);
    assert_eq!(body["ui"], json!({"theme": "system", "language": "system"}));
    Ok(())
}

#[tokio::test]
async fn import_from_a_document_keeps_the_language() -> TestResult {
    let api = api()?;
    write_ui(&api, "l1", 0, json!({"theme": "system", "language": "ko"})).await?;
    let (status, created) = api
        .post("/api/v1/documents", json!({"request_id": "c1"}))
        .await?;
    assert_eq!(status, StatusCode::CREATED);
    let document = created["document"]["id"]
        .as_str()
        .ok_or("the created document has no id")?
        .to_owned();
    let (status, body) = api
        .post(
            "/api/v1/preferences/import",
            json!({"request_id": "i1", "expected_revision": 1, "document": document}),
        )
        .await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["revision"], 2);
    assert_eq!(body["ui"], json!({"theme": "system", "language": "ko"}));
    Ok(())
}

#[tokio::test]
async fn a_stored_file_without_a_language_reads_as_system() -> TestResult {
    let files = [
        r#"{"format":"chemifree.preferences","format_version":2,"revision":1,"ui":{"theme":"dark"},"new_documents":{},"mass_precision":{"decimals":2}}"#,
        r#"{"format":"chemifree.preferences","format_version":1,"revision":1,"ui":{"theme":"dark"},"new_documents":{}}"#,
    ];
    for file in files {
        let api = api()?;
        std::fs::write(api.data.path().join("preferences.json"), file)?;
        let (status, body) = api.get("/api/v1/preferences").await?;
        assert_eq!(status, StatusCode::OK, "stored file {file}");
        assert_eq!(body["revision"], 1, "stored file {file}");
        assert_eq!(
            body["ui"],
            json!({"theme": "dark", "language": "system"}),
            "stored file {file}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn the_stored_file_names_a_language_only_when_it_is_not_system() -> TestResult {
    let api = api()?;
    write_ui(&api, "s1", 0, json!({"theme": "system", "language": "ko"})).await?;
    let stored: Value = serde_json::from_slice(&stored_file(&api)?)?;
    assert_eq!(stored["ui"], json!({"theme": "system", "language": "ko"}));
    write_ui(
        &api,
        "s2",
        1,
        json!({"theme": "system", "language": "system"}),
    )
    .await?;
    let stored: Value = serde_json::from_slice(&stored_file(&api)?)?;
    assert_eq!(
        stored["ui"],
        json!({"theme": "system"}),
        "a system language is not written"
    );
    let (_, body) = api.get("/api/v1/preferences").await?;
    assert_eq!(body["ui"], json!({"theme": "system", "language": "system"}));
    Ok(())
}
