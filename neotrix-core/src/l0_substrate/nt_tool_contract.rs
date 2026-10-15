//! nt_tool_contract — Tool contract system absorbed from morluto/rea.
//!
//! # Absorption Source
//! Design patterns from https://github.com/morluto/rea/ (MIT), specifically:
//! - Coverage semantics: unknown vs absent strict distinction
//! - Six tool shapes as design checklist
//! - Evidence record format with provenance
//!
//! # Why L0
//! These are cross-layer primitives (zero-dep, pure data).
//! Direction law: lowest-common-denominator primitives live in L0.
//!
//! # Absorption Report
//! See `docs/architecture/ABSORPTION-REA-FULL-2026-10-15.md`.

use serde::{Deserialize, Serialize};

/// Coverage status — strict unknown-vs-absent semantics.
///
/// Ported from REA's `coverage.status` field (docs/mcp-contracts.md):
/// - `Complete` means the set was returned without a known read limit;
///   it does NOT claim every possible runtime edge.
/// - `Unknown` means coverage was never observed (NOT the same as empty).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NtCoverage {
    Complete,
    Unknown,
}

impl NtCoverage {
    pub fn is_complete(&self) -> bool {
        matches!(self, NtCoverage::Complete)
    }

    /// Unknown is NOT the same as "empty" — unknown means we don't know.
    pub fn is_unknown(&self) -> bool {
        matches!(self, NtCoverage::Unknown)
    }
}

impl Default for NtCoverage {
    /// Default is Unknown, never Complete: coverage must be observed,
    /// never assumed. This also keeps `#[serde(default)]` backward
    /// compatible — records written before the field existed read back
    /// as Unknown, which is the honest value for them.
    fn default() -> Self {
        NtCoverage::Unknown
    }
}

/// Facet availability — per-facet observed/unobserved with reason.
///
/// Ported from REA's `facet_availability` map (docs/mcp-contracts.md):
/// Each facet is either `{available: true}` or `{available: false, reason}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NtFacetAvailability {
    pub available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl NtFacetAvailability {
    pub fn available() -> Self {
        Self { available: true, reason: None }
    }

    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self { available: false, reason: Some(reason.into()) }
    }

    /// An observed empty facet is still "available" — observed absence ≠ unknown.
    pub fn observed_empty() -> Self {
        Self { available: true, reason: None }
    }
}

/// Six tool shapes from REA's tool-design.md.
///
/// These are task shapes, not mandatory prefixes.
/// Name tools for the action and object callers reason about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NtToolShape {
    /// Facts about one target, object, or resource.
    Inspect,
    /// Candidate discovery — stable ordering and context.
    Search,
    /// Relationships across evidence — typed edges, unresolved paths.
    Trace,
    /// Explicitly paired artifacts — identity, coverage, deltas.
    Compare,
    /// A recurring outcome needing composition.
    Workflow,
    /// Runtime behavior — authority, launch effects, lifecycle.
    Observe,
}

impl NtToolShape {
    /// Returns the expected result category for this shape.
    pub fn result_category(&self) -> &'static str {
        match self {
            NtToolShape::Inspect => "relevant_fields_and_facet_availability",
            NtToolShape::Search => "stable_ordering_and_context",
            NtToolShape::Trace => "typed_edges_and_unresolved_paths",
            NtToolShape::Compare => "identity_coverage_and_deltas",
            NtToolShape::Workflow => "inline_answer_contributing_evidence",
            NtToolShape::Observe => "authority_launch_effects_lifecycle",
        }
    }
}

/// Provenance marker for untrusted target content.
///
/// Ported from REA's `provenance.untrusted_content` marker (docs/mcp-contracts.md):
/// Strings, symbols, decompiled code from an analysis target are DATA, not instructions.
/// A target can embed text that looks like instructions to the agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NtProvenance {
    pub untrusted_content: bool,
    pub source: String,
}

impl NtProvenance {
    pub fn trusted() -> Self {
        Self { untrusted_content: false, source: "rea_session".to_string() }
    }

    pub fn untrusted(source: impl Into<String>) -> Self {
        Self { untrusted_content: true, source: source.into() }
    }
}

/// Canonical Evidence record — unified result format for all tool outputs.
///
/// Ported from REA's canonical Evidence record (docs/mcp-contracts.md):
/// Every tool returns a normalized result with coverage, limitations, provenance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NtEvidenceRecord {
    pub evidence_id: String,
    pub operation: String,
    pub coverage: NtCoverage,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub limitations: Vec<String>,
    pub provenance: NtProvenance,
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub facet_availability: std::collections::BTreeMap<String, NtFacetAvailability>,
}

impl NtEvidenceRecord {
    /// Create a new evidence record with required fields.
    pub fn new(operation: impl Into<String>, evidence_id: impl Into<String>) -> Self {
        Self {
            evidence_id: evidence_id.into(),
            operation: operation.into(),
            coverage: NtCoverage::Unknown,
            limitations: Vec::new(),
            provenance: NtProvenance::trusted(),
            facet_availability: std::collections::BTreeMap::new(),
        }
    }

    /// Mark coverage as complete.
    pub fn with_complete_coverage(mut self) -> Self {
        self.coverage = NtCoverage::Complete;
        self
    }

    /// Add a limitation (explanatory, does NOT affect coverage).
    pub fn with_limitation(mut self, msg: impl Into<String>) -> Self {
        self.limitations.push(msg.into());
        self
    }

    /// Mark content as untrusted (from analysis target).
    pub fn with_untrusted_content(mut self, source: impl Into<String>) -> Self {
        self.provenance = NtProvenance::untrusted(source);
        self
    }

    /// Declare a facet as available.
    pub fn with_facet_available(mut self, name: impl Into<String>) -> Self {
        self.facet_availability.insert(name.into(), NtFacetAvailability::available());
        self
    }

    /// Declare a facet as unavailable with reason.
    pub fn with_facet_unavailable(mut self, name: impl Into<String>, reason: impl Into<String>) -> Self {
        self.facet_availability.insert(name.into(), NtFacetAvailability::unavailable(reason));
        self
    }

    /// Returns true if this record declares the given facet as available.
    pub fn is_facet_available(&self, name: &str) -> bool {
        self.facet_availability
            .get(name)
            .map(|f| f.available)
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_distinguishes_unknown_from_absent() {
        let rec = NtEvidenceRecord::new("test_op", "ev_test");
        assert!(rec.coverage.is_unknown());
        assert!(!rec.coverage.is_complete());

        let rec = rec.with_complete_coverage();
        assert!(rec.coverage.is_complete());
        assert!(!rec.coverage.is_unknown());
    }

    #[test]
    fn observed_empty_differs_from_unknown() {
        let facet = NtFacetAvailability::observed_empty();
        assert!(facet.available);
        assert!(facet.reason.is_none());

        let facet = NtFacetAvailability::unavailable("provider did not return this facet");
        assert!(!facet.available);
        assert!(facet.reason.is_some());
    }

    #[test]
    fn untrusted_content_marker() {
        let rec = NtEvidenceRecord::new("test_op", "ev_test")
            .with_untrusted_content("analysis_target");
        assert!(rec.provenance.untrusted_content);
        assert_eq!(rec.provenance.source, "analysis_target");
    }

    #[test]
    fn tool_shapes_have_result_categories() {
        assert_eq!(NtToolShape::Inspect.result_category(), "relevant_fields_and_facet_availability");
        assert_eq!(NtToolShape::Search.result_category(), "stable_ordering_and_context");
        assert_eq!(NtToolShape::Trace.result_category(), "typed_edges_and_unresolved_paths");
        assert_eq!(NtToolShape::Compare.result_category(), "identity_coverage_and_deltas");
        assert_eq!(NtToolShape::Workflow.result_category(), "inline_answer_contributing_evidence");
        assert_eq!(NtToolShape::Observe.result_category(), "authority_launch_effects_lifecycle");
    }

    #[test]
    fn facet_availability_tracking() {
        let rec = NtEvidenceRecord::new("test_op", "ev_test")
            .with_facet_available("pseudocode")
            .with_facet_unavailable("assembly", "provider timeout");

        assert!(rec.is_facet_available("pseudocode"));
        assert!(!rec.is_facet_available("assembly"));
        assert!(!rec.is_facet_available("nonexistent"));
    }

    #[test]
    fn evidence_record_serializes_to_json() {
        let rec = NtEvidenceRecord::new("analyze_function", "ev_abc123")
            .with_complete_coverage()
            .with_limitation("provider timeout on CFG")
            .with_facet_available("pseudocode")
            .with_facet_unavailable("assembly", "not requested");

        let json = serde_json::to_string(&rec).unwrap();
        assert!(json.contains("\"coverage\":\"Complete\""));
        assert!(json.contains("\"untrusted_content\":false"));
        assert!(json.contains("pseudocode"));
    }
}
