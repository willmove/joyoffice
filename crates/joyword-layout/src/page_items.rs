use super::Placed;
use std::{
    fmt,
    ops::{Deref, DerefMut},
    sync::Arc,
};

/// Body fragments shared by successive layouts. Editing a page detaches only its
/// own list, so background rendering and hit tests on older snapshots remain valid.
#[derive(Clone, Default)]
pub struct PageItems(Arc<Vec<Placed>>);

impl From<Vec<Placed>> for PageItems {
    fn from(items: Vec<Placed>) -> Self {
        Self(Arc::new(items))
    }
}

impl FromIterator<Placed> for PageItems {
    fn from_iter<I: IntoIterator<Item = Placed>>(it: I) -> Self {
        Vec::from_iter(it).into()
    }
}

impl Deref for PageItems {
    type Target = Vec<Placed>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for PageItems {
    fn deref_mut(&mut self) -> &mut Self::Target {
        Arc::make_mut(&mut self.0)
    }
}

impl<'a> IntoIterator for &'a PageItems {
    type Item = &'a Placed;
    type IntoIter = std::slice::Iter<'a, Placed>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a> IntoIterator for &'a mut PageItems {
    type Item = &'a mut Placed;
    type IntoIter = std::slice::IterMut<'a, Placed>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl IntoIterator for PageItems {
    type Item = Placed;
    type IntoIter = std::vec::IntoIter<Placed>;
    fn into_iter(self) -> Self::IntoIter {
        Arc::unwrap_or_clone(self.0).into_iter()
    }
}

impl fmt::Debug for PageItems {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
