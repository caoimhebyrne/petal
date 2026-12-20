use std::collections::{HashMap, VecDeque};

use petal_core::Id;
use petal_typecheck::TypeId;

use crate::FunctionId;

type InstanceKey = (petal_ast::FunctionId, Vec<TypeId>);

#[derive(Default)]
pub(super) struct Instances {
    ids: HashMap<InstanceKey, FunctionId>,
    pub queue: VecDeque<InstanceKey>,
}

impl Instances {
    pub fn get_or_queue(&mut self, key: InstanceKey) -> FunctionId {
        if let Some(id) = self.ids.get(&key) {
            return *id;
        }

        let id = FunctionId::from_index(self.ids.len());
        self.ids.insert(key.clone(), id);
        self.queue.push_back(key);
        id
    }
}
