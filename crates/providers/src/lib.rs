//! Infrastructure implementations of inner-layer ports.
//! The optional native InChI adapter requires an explicit checked library registration.
//! User documents and preferences are local JSON files;
//! explicitly selected external data is checked through an application-owned registry.
//! The PNG rasterizer and the PDF writer draw with the bundled fonts only
//! (fonts.rs, raster.rs, pdf.rs).

pub mod cdx;
pub mod cdxml;
mod ctfile;
mod data_directory;
mod file_format;
mod file_store;
mod fonts;
mod inchi;
pub mod interchange_codec;
mod opaque_policy;
pub mod pdf;
pub mod png_image;
mod preference_store;
pub mod raster;
mod server_lock;
mod smiles;

use chemifree_application::CapabilityCatalog;
use chemifree_domain::{Capability, CapabilityId, ImplementationStatus};

pub use ctfile::V2000Codec;
pub use data_directory::{
    DirectoryDataSource, configure_selected_registry, load_selected_registry,
};
pub use file_store::{FileDocumentRepository, MAX_DOCUMENT_BYTES, default_data_dir};
pub use inchi::{InchiRegistration, RegisteredInchiProvider};
pub use preference_store::FilePreferenceStore;
pub use server_lock::{LockHolder, ServerLock, ServerLockError};
pub use smiles::{MAX_BRANCH_DEPTH, MAX_INPUT_BYTES, MAX_RING_LABEL, OpenSmilesCodec};

/// Actual implementation status. Change an entry only together with its real operation.
#[derive(Clone, Copy, Default)]
pub struct LocalCapabilities;

impl CapabilityCatalog for LocalCapabilities {
    fn capabilities(&self) -> Vec<Capability> {
        use CapabilityId::{
            Authentication, DocumentEditing, FormatConversion, LocalModelLoading, Persistence,
            RuntimeInspection, StructureAnalysis, WindowsBridge,
        };
        use ImplementationStatus::{Available, NotImplemented};

        vec![
            Capability {
                id: RuntimeInspection,
                label: "Runtime inspection",
                status: Available,
                description: "Read the local service health and implementation status through HTTP or CLI.",
            },
            Capability {
                id: DocumentEditing,
                label: "Document editing",
                status: Available,
                description: "Create and edit drawings with atomic transactions and undo/redo. Chemistry inspection is a separate read-only operation.",
            },
            Capability {
                id: StructureAnalysis,
                label: "Valence inspection",
                status: Available,
                description: "Read-only valence and non-vertex hydrogen inspection for a bounded model. See the operation catalog for other available analyses and their limits.",
            },
            Capability {
                id: FormatConversion,
                label: "Import and export",
                status: NotImplemented,
                description: "No chemical file readers, writers, or format conversion are connected.",
            },
            Capability {
                id: LocalModelLoading,
                label: "Local model loading",
                status: NotImplemented,
                description: "A trusted local registry can load a limited set of external data profiles. No model engine or model data is included; verified data alone does not run a calculation.",
            },
            Capability {
                id: Persistence,
                label: "Saved documents",
                status: Available,
                description: "Save and reopen documents as local Chemifree JSON files with atomic replace, revision checks, cross-process save locks, autosaved recovery drafts, and save as copy. No database, sync, or sharing.",
            },
            Capability {
                id: Authentication,
                label: "Authentication",
                status: NotImplemented,
                description: "No user accounts. The loopback API guards writes with a per-process session token and Host/Origin checks, which do not separate local OS users.",
            },
            Capability {
                id: WindowsBridge,
                label: "Windows integration",
                status: NotImplemented,
                description: "No desktop automation, COM bridge, or Windows application integration is connected.",
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_connected_operations_are_available() {
        let capabilities = LocalCapabilities.capabilities();
        assert_eq!(capabilities.len(), 8);
        let available: Vec<_> = capabilities
            .iter()
            .filter(|capability| capability.status == ImplementationStatus::Available)
            .map(|capability| capability.id)
            .collect();
        assert_eq!(
            available,
            [
                CapabilityId::RuntimeInspection,
                CapabilityId::DocumentEditing,
                CapabilityId::StructureAnalysis,
                CapabilityId::Persistence
            ]
        );

        let ids: std::collections::HashSet<_> = capabilities
            .iter()
            .map(|capability| capability.id.as_str())
            .collect();
        assert_eq!(ids.len(), capabilities.len());
    }
}
