//! AI Infrastructure module for NeoTrix.
//!
//! Integrates patterns from arcboxlabs/arcbox:
//! - Isolated environments for AI agents
//! - Fast boot manager (<200ms target)
//! - OCI-compatible container abstraction
//! - Boot and resource metrics tracking
//! - Multi-agent inspection and repair system

pub mod nt_boot;
pub mod nt_inspection;
pub mod nt_isolate;
pub mod nt_metrics;
pub mod nt_oci_runtime;

pub use nt_boot::FastBootManager;
pub use nt_inspection::InspectionOrchestrator;
pub use nt_isolate::IsolatedEnvironment;
pub use nt_metrics::FleetMetrics;
pub use nt_oci_runtime::OciRuntime;
