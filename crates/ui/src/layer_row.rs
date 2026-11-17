//! One row in the layer list.

use crate::*;

/// Everything the shell needs to describe one layer.
pub(crate) struct LayerRow {
    pub(crate) name: String,
    /// The name lowercased, so a search does not lowercase every row every
    /// frame.
    pub(crate) name_lower: String,
    pub(crate) ty: etcharion_model::LayerType,
    /// The type spelled the way the table shows it, lowercased, for the same
    /// reason.
    pub(crate) ty_lower: String,
    pub(crate) side: etcharion_model::LayerSide,
    pub(crate) visible: bool,
    pub(crate) objects: usize,
    pub(crate) apertures: Vec<(u32, usize)>,
}

impl LayerRow {
    /// Builds a row from a board layer, counting its objects per aperture.
    ///
    /// The only way a row is built: the layer table and the load path both come
    /// through here, so the lowercased search fields and the aperture counts
    /// cannot drift apart.
    pub(crate) fn for_layer(layer: &etcharion_model::Layer, visible: bool) -> Self {
        let mut counts: std::collections::BTreeMap<u32, usize> = std::collections::BTreeMap::new();
        for object in &layer.objects {
            *counts.entry(object.aperture).or_default() += 1;
        }
        Self {
            name_lower: layer.name.to_lowercase(),
            ty_lower: layer.ty.to_string().to_lowercase(),
            name: layer.name.clone(),
            ty: layer.ty,
            side: layer.side,
            visible,
            objects: layer.len(),
            apertures: counts.into_iter().collect(),
        }
    }
}

impl LayerRow {
    /// The coarse bucket, derived from the type.
    pub(crate) fn kind(&self) -> LayerKind {
        self.ty.kind()
    }

    /// Whether Stencil shows this layer: the two copper sides and the two
    /// paste masks, and nothing else.
    pub(crate) fn on_stencil(&self) -> bool {
        matches!(
            self.ty,
            etcharion_model::LayerType::Top
                | etcharion_model::LayerType::Bottom
                | etcharion_model::LayerType::PasteMaskTop
                | etcharion_model::LayerType::PasteMaskBottom
        )
    }
}

/// What a double click on a layer does to the stack.
///
/// Three states, because the row has three jobs: a hidden layer joins the
/// visible ones, a visible layer becomes the only one (remembering the rest),
/// and the layer that is already alone brings the rest back. A plain toggle —
/// what this used to do — made "show me only this one" a two-step chore on a
/// stack of nine layers, and left no way back.
///
/// Returns the new flags and what to remember for the restore, or `None` when
/// nothing is worth remembering.
pub(crate) fn double_click_visibility(
    visible: &[bool],
    picked: usize,
    restore: Option<&[bool]>,
) -> (Vec<bool>, Option<Vec<bool>>) {
    let mut next = visible.to_vec();
    if picked >= next.len() {
        return (next, restore.map(<[bool]>::to_vec));
    }
    let shown = visible.iter().filter(|on| **on).count();
    match (visible[picked], shown) {
        // A hidden layer is added to what is already there.
        (false, _) => {
            next[picked] = true;
            (next, None)
        }
        // The only visible layer steps back to the stack before the solo.
        (true, 1) => match restore {
            Some(previous) if previous.len() == next.len() => (previous.to_vec(), None),
            _ => (next, None),
        },
        // Everything else goes away and this layer keeps its row.
        (true, _) => {
            for (index, on) in next.iter_mut().enumerate() {
                *on = index == picked;
            }
            (next, Some(visible.to_vec()))
        }
    }
}

/// The visibility flags the board pass, picking and snapping share.
///
/// Stencil draws only its four layers, so the mask belongs here rather than in
/// each caller.
pub(crate) fn visible_flags(layers: &[LayerRow], mode: Mode) -> Vec<bool> {
    let stencil = mode == Mode::Stencil;
    layers
        .iter()
        .map(|layer| layer.visible && (!stencil || layer.on_stencil()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_double_click_isolates_a_visible_layer_and_adds_a_hidden_one() {
        let all = [true, true, true];
        // A visible layer among others becomes the only one, and the stack is
        // remembered so a second double click can bring it back.
        let (next, restore) = double_click_visibility(&all, 1, None);
        assert_eq!(next, [false, true, false]);
        assert_eq!(restore.as_deref(), Some(&all[..]));

        // A hidden layer joins instead of replacing: clicking hidden rows adds
        // them one by one.
        let (next, restore) = double_click_visibility(&[false, true, false], 2, None);
        assert_eq!(next, [false, true, true]);
        assert_eq!(restore, None, "adding does not start a solo");

        // The layer that is alone steps back to what was there before it.
        let (next, restore) = double_click_visibility(&[false, true, false], 1, Some(&all));
        assert_eq!(next, all);
        assert_eq!(restore, None);

        // Alone with nothing remembered changes nothing.
        let (next, restore) = double_click_visibility(&[false, true, false], 1, None);
        assert_eq!(next, [false, true, false]);
        assert_eq!(restore, None);

        // An index past the end is ignored rather than panicking.
        let (next, _) = double_click_visibility(&all, 7, None);
        assert_eq!(next, all);
    }
}
