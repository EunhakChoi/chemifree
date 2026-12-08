//! Format routing for document.import and document.export: the backend kinds, the routing
//! method, the not-connected reply and the other-raster refusal.

use serde_json::{Map, Value};

use crate::{Application, CapabilityCatalog, DocumentRepository};

use super::diagnostic;
use super::reply::Diagnostic;

/// Which provider serves a `document.import` or `document.export` request.
pub(super) enum Backend {
    Smiles,
    Interchange,
    Ct,
    /// The bounded SVG drawing: export only. It has no codec of its own, but it is served only
    /// by an application with a format codec connected.
    Svg,
    /// The PNG picture of the SVG drawing: export only. Like SVG it is served only by an
    /// application with a format codec connected; the export itself checks the rasterizer.
    Png,
    /// The PDF of the SVG drawing: export only. Like SVG and PNG it is served only by an
    /// application with a format codec connected; the export itself checks the PDF writer.
    Pdf,
    /// A raster format other than PNG (JPEG, GIF, BMP, TIFF or WebP): never read or written.
    OtherRaster,
    /// The format names a provider that is not connected.
    NotConnected(&'static str),
}

pub(super) fn not_connected(provider: &str) -> Diagnostic {
    diagnostic(
        "unsupported_format",
        format!("The {provider} provider is not connected."),
        Map::new(),
    )
}

/// The refusal of a raster format other than PNG, for import and export alike.
pub(super) fn other_raster() -> Diagnostic {
    diagnostic(
        "unsupported_format",
        "JPEG, GIF, BMP, TIFF and WebP are not supported; PNG is the only raster format, and it is written by document.export only.",
        Map::new(),
    )
}

impl<C: CapabilityCatalog, R: DocumentRepository> Application<C, R> {
    /// The provider for the request's `format`, decided once for import and export alike. A
    /// format that no provider names goes to MOL/SDF, which refuses it as a parameter error;
    /// with only the rich interchange provider connected, that provider refuses it.
    pub(super) fn format_backend(&self, parameters: &Value) -> Backend {
        let (backend, provider, connected) = match parameters.get("format").and_then(Value::as_str)
        {
            Some("smiles") => (Backend::Smiles, "SMILES", self.smiles_codec.is_some()),
            Some("cdxml" | "cdx") => (
                Backend::Interchange,
                "rich interchange",
                self.interchange_codec.is_some(),
            ),
            Some("mol" | "sdf" | "mol-v2000" | "mol-v3000") => {
                (Backend::Ct, "MOL/SDF", self.ctfile_codec.is_some())
            }
            // SVG, PNG, PDF and the other raster names have no codec of their own, so they have no
            // `connected` check. Document import and export are executable only when a format
            // codec is attached (see `with_format_text`). Under preserve-semantics, a bare
            // `Application::new` refuses them all as not_running before this call; legacy-observed
            // refuses them earlier as profile_unavailable.
            Some("svg") => return Backend::Svg,
            Some("png") => return Backend::Png,
            Some("pdf") => return Backend::Pdf,
            Some("jpeg" | "jpg" | "gif" | "bmp" | "tiff" | "tif" | "webp") => {
                return Backend::OtherRaster;
            }
            _ if self.ctfile_codec.is_none() && self.interchange_codec.is_some() => {
                return Backend::Interchange;
            }
            _ => return Backend::Ct,
        };
        if connected {
            backend
        } else {
            Backend::NotConnected(provider)
        }
    }
}
