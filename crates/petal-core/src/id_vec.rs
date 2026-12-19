use std::{
    fmt::Debug,
    marker::PhantomData,
    ops::{Index, IndexMut},
};

// This should probably live somewhere outside of the IR crate, but it's only used here for now.
pub trait Id: Debug + Copy {
    fn from_index(index: usize) -> Self;
    fn index(self) -> usize;
}

#[derive(Debug)]
pub struct IdVec<I: Id, T> {
    items: Vec<T>,
    id: PhantomData<I>,
}

impl<I: Id, T> IdVec<I, T> {
    pub fn push(&mut self, item: T) -> I {
        let id = I::from_index(self.items.len());
        self.items.push(item);
        id
    }

    pub fn iter_items(&self) -> impl Iterator<Item = &T> {
        self.items.iter()
    }

    pub fn iter(&self) -> impl Iterator<Item = (I, &T)> {
        self.iter_items()
            .enumerate()
            .map(|(index, it)| (I::from_index(index), it))
    }
}

impl<I: Id, T> Index<I> for IdVec<I, T> {
    type Output = T;

    fn index(&self, index: I) -> &Self::Output {
        &self.items[index.index()]
    }
}

impl<I: Id, T> IndexMut<I> for IdVec<I, T> {
    fn index_mut(&mut self, index: I) -> &mut Self::Output {
        &mut self.items[index.index()]
    }
}

impl<I: Id, T> Default for IdVec<I, T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            id: PhantomData,
        }
    }
}
