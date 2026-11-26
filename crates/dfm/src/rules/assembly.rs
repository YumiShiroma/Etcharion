//! assembly rules.

use crate::*;

/// Assembly sanity: unique references, complete rows and placement on the board.
///
/// These checks do not need a profile: a duplicate reference or a component
/// outside the outline is wrong for every fabricator.
pub(crate) fn check_assembly(board: &Board, findings: &mut Vec<Finding>) {
    let mut references: BTreeMap<&str, usize> = BTreeMap::new();
    for component in &board.components {
        *references.entry(component.reference.as_str()).or_default() += 1;
    }
    for (reference, count) in references {
        if count < 2 {
            continue;
        }
        let position = board
            .components
            .iter()
            .find(|component| component.reference == reference)
            .map_or([0, 0], |component| {
                [component.position.x.get(), component.position.y.get()]
            });
        findings.push(Finding {
            rule: "assembly.reference".to_owned(),
            severity: Severity::Error,
            count: 1,
            layer: String::new(),
            layer_index: None,
            measured_nm: count as i64,
            limit_nm: 1,
            position_nm: position,
            message: format!("duplicate reference `{reference}`"),
            sites: Vec::new(),
        });
    }

    let bounds = board.bounds();
    for component in &board.components {
        let position = [component.position.x.get(), component.position.y.get()];
        if component.value.trim().is_empty() || component.footprint.trim().is_empty() {
            findings.push(Finding {
                rule: "assembly.missing".to_owned(),
                severity: Severity::Warning,
                count: 1,
                layer: String::new(),
                layer_index: None,
                measured_nm: 0,
                limit_nm: 1,
                position_nm: position,
                message: format!(
                    "component `{}` has no value or footprint",
                    component.reference
                ),
                sites: Vec::new(),
            });
        }
        if let Some(bounds) = bounds
            && !bounds.contains(component.position)
        {
            let dx = (bounds.min().x.get() - component.position.x.get())
                .max(component.position.x.get() - bounds.max().x.get())
                .max(0);
            let dy = (bounds.min().y.get() - component.position.y.get())
                .max(component.position.y.get() - bounds.max().y.get())
                .max(0);
            findings.push(Finding {
                rule: "assembly.component_outside".to_owned(),
                severity: Severity::Warning,
                count: 1,
                layer: String::new(),
                layer_index: None,
                measured_nm: dx.max(dy),
                limit_nm: 0,
                position_nm: position,
                message: format!(
                    "component `{}` is outside the board outline",
                    component.reference
                ),
                sites: Vec::new(),
            });
        }
    }
}
