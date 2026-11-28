//! The finished report: counts, JSON and Markdown.

use crate::*;
use etcharion_model::Nm;

impl Report {
    /// Counts active findings of one severity.
    ///
    /// The dock asks for the three counts several times per frame. Waivers are
    /// usually none and never many, so the set is built only when there are
    /// any: checking each finding against each waiver made the count grow with
    /// the product of the two.
    #[must_use]
    pub fn count(&self, severity: Severity) -> usize {
        if self.waived.is_empty() {
            return self
                .findings
                .iter()
                .filter(|finding| finding.severity == severity)
                .count();
        }
        let waived: BTreeSet<usize> = self.waived.iter().map(|waived| waived.index).collect();
        self.findings
            .iter()
            .enumerate()
            .filter(|(index, finding)| finding.severity == severity && !waived.contains(index))
            .count()
    }

    /// Number of waived findings.
    #[must_use]
    pub fn waived_count(&self) -> usize {
        self.waived.len()
    }

    /// Number of violations the waived findings stand for.
    ///
    /// One clearance finding can stand for hundreds of sites; the header and
    /// the checklist say how many places a waiver silenced, not how many rows
    /// were folded away.
    #[must_use]
    pub fn waived_instances(&self) -> usize {
        self.waived
            .iter()
            .filter_map(|waived| self.findings.get(waived.index))
            .map(|finding| finding.count)
            .sum()
    }

    /// Whether a finding index was accepted by a waiver.
    #[must_use]
    pub fn is_waived(&self, index: usize) -> bool {
        self.waived.iter().any(|waived| waived.index == index)
    }

    /// Applies waivers to the report. Measurements are not changed.
    pub fn apply_waivers(&mut self, waivers: &[Waiver]) {
        for waiver in waivers {
            for (index, finding) in self.findings.iter().enumerate() {
                if !waiver.accepts(finding, &self.profile) {
                    continue;
                }
                if self.is_waived(index) {
                    continue;
                }
                self.waived.push(WaivedFinding {
                    index,
                    rule: finding.rule.clone(),
                    layer: finding.layer.clone(),
                    position_nm: finding.position_nm,
                    reason: waiver.reason.clone(),
                });
            }
        }
    }

    /// Recomputes the waived list from the waivers that remain.
    ///
    /// Un-waiving one rule must restore exactly the findings the other waivers
    /// accepted, so the list is rebuilt rather than patched.
    pub fn rebuild_waivers(&mut self, waivers: &[Waiver]) {
        self.waived.clear();
        self.apply_waivers(waivers);
    }

    /// Renders the report as JSON.
    ///
    /// # Errors
    ///
    /// Returns [`DfmError::Profile`] if serialisation fails, which it cannot in
    /// practice.
    pub fn to_json(&self) -> Result<String, DfmError> {
        serde_json::to_string_pretty(self).map_err(|error| DfmError::Profile(error.to_string()))
    }

    /// One line naming how many nets the run had and where they came from.
    ///
    /// The Markdown header and the interface's netlist row both print this, so
    /// the two cannot disagree about whether a run used an imported file.
    #[must_use]
    pub fn net_summary(&self) -> String {
        match self.net_source {
            Some(NetSource::Imported)
                if self
                    .netlist
                    .as_ref()
                    .is_some_and(|netlist| netlist.matched > 0) =>
            {
                if self
                    .netlist
                    .as_ref()
                    .is_some_and(|netlist| netlist.propagated > 0)
                {
                    format!("Nets: {} imported (netlist, propagated)", self.nets)
                } else {
                    format!("Nets: {} imported (netlist)", self.nets)
                }
            }
            Some(source) => format!("Nets: {} {}", self.nets, source.label()),
            None => "Nets: not checked".to_owned(),
        }
    }

    /// Renders the report as Markdown.
    #[must_use]
    pub fn to_markdown(&self) -> String {
        let mut text = format!("# DFM report\n\nProfile: **{}**\n\n", self.profile);
        if let Some(template) = &self.template {
            let level = self.level.as_deref().unwrap_or("unknown");
            let foil = self
                .foil_um
                .map_or_else(String::new, |foil| format!(", foil {foil} µm"));
            text.push_str(&format!(
                "Template: **{template}** — level {level}{foil}\n\n"
            ));
        }
        let nets = self.net_summary();
        text.push_str(&format!("{nets}\n\n"));
        if let Some(netlist) = &self.netlist {
            text.push_str(&format!(
                "Netlist: {} ({} nets, {} pads matched, {} objects named through their group)\n",
                netlist.label, netlist.nets, netlist.matched, netlist.propagated
            ));
            if netlist.unnamed_groups > 0 {
                let kinds = netlist
                    .unnamed_kinds
                    .iter()
                    .map(|(kind, count)| format!("{count} {kind}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                text.push_str(&format!(
                    "netlist: {} conductors ({} objects) stayed unnamed: {} (mounting-hole rings, logos or test coupons)\n",
                    netlist.unnamed_groups, netlist.unnamed_objects, kinds
                ));
            }
            if netlist.unmatched > 0 {
                text.push_str(&format!(
                    "netlist: {} pads did not match the artwork\n",
                    netlist.unmatched
                ));
            }
            if netlist.ambiguous > 0 {
                text.push_str(&format!(
                    "netlist: {} pads contained more than one point; the smallest was named\n",
                    netlist.ambiguous
                ));
            }
            if netlist.skipped > 0 {
                text.push_str(&format!(
                    "netlist: {} malformed records were skipped\n",
                    netlist.skipped
                ));
            }
            text.push('\n');
        }
        if let Some(spacing) = &self.spacing
            && spacing.ipc_nm > spacing.profile_nm
        {
            let profile = if spacing.profile_nm > 0 {
                format!("{:.3}", Nm::new(spacing.profile_nm).to_mm())
            } else {
                "unset".to_owned()
            };
            text.push_str(&format!(
                "Spacing: profile {profile} · IPC-2221B {:.2} ({:?}, {} V)\n\n",
                Nm::new(spacing.ipc_nm).to_mm(),
                spacing.condition,
                spacing.voltage_v
            ));
        }
        text.push_str(&format!(
            "IPC class: {}\n\n| Severity | Count |\n|---|---:|\n| error | {} |\n| warning | {} |\n| info | {} |\n",
            self.ipc_class,
            self.count(Severity::Error),
            self.count(Severity::Warning),
            self.count(Severity::Info)
        ));
        if self.waived_count() > 0 {
            text.push_str(&format!("\n{} finding(s) waived.\n", self.waived_count()));
        }
        if self.findings.is_empty() {
            text.push_str("\nNo findings.\n");
            return text;
        }
        text.push_str("\n| Rule | Severity | Layer | Count | Measured | Limit | Position |\n|---|---|---|---:|---:|---:|---|\n");
        for finding in &self.findings {
            text.push_str(&format!(
                "| {} | {:?} | {} | {} | {} mm | {} mm | {:.3}, {:.3} |\n",
                finding.rule,
                finding.severity,
                finding.layer,
                finding.count,
                mm(finding.measured_nm),
                mm(finding.limit_nm),
                Nm::new(finding.position_nm[0]).to_mm(),
                Nm::new(finding.position_nm[1]).to_mm()
            ));
        }
        text
    }
}
