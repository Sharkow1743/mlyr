use std::any::{Any, TypeId};
use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::sync::Arc;

/// A key for [`ProviderExtensions`]
pub struct Key<T: Any + Send + Sync> {
    name: &'static str,
    _marker: PhantomData<fn() -> T>,
}

impl<T: Any + Send + Sync> Key<T> {
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            _marker: PhantomData,
        }
    }

    pub const fn name(&self) -> &'static str {
        self.name
    }
}

impl<T: Any + Send + Sync> Copy for Key<T> {}

impl<T: Any + Send + Sync> Clone for Key<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Any + Send + Sync> fmt::Debug for Key<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Key")
            .field("name", &self.name)
            .field("type", &std::any::type_name::<T>())
            .finish()
    }
}

impl<T: Any + Send + Sync> PartialEq for Key<T> {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl<T: Any + Send + Sync> Eq for Key<T> {}

impl<T: Any + Send + Sync> Hash for Key<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.name.hash(state);
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct ExtensionKey {
    name: Cow<'static, str>,
    type_id: TypeId,
}

#[derive(Clone)]
struct ExtensionEntry {
    value: Arc<dyn Any + Send + Sync>,
    eq_fn: fn(&dyn Any, &dyn Any) -> bool,
}

fn eq_for_type<T: PartialEq + 'static>(a: &dyn Any, b: &dyn Any) -> bool {
    match (a.downcast_ref::<T>(), b.downcast_ref::<T>()) {
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

/// Named type-erased extension map carried on [`TrackQuery`](super::TrackQuery)
/// Keyed by both name and [`TypeId`], preventing collisions between different types with identical names
#[derive(Clone, Default)]
pub struct ProviderExtensions {
    map: HashMap<ExtensionKey, ExtensionEntry>,
}

impl ProviderExtensions {
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
        }
    }

    pub fn insert<T: Any + Send + Sync + 'static>(&mut self, key: Key<T>, value: T) {
        self.insert_named(Cow::Borrowed(key.name), value);
    }

    pub fn with<T: Any + Send + Sync + 'static>(mut self, key: Key<T>, value: T) -> Self {
        self.insert(key, value);
        self
    }

    pub fn insert_named<T: Any + Send + Sync + 'static>(
        &mut self,
        name: impl Into<Cow<'static, str>>,
        value: T,
    ) {
        let type_id = TypeId::of::<T>();
        let ext_key = ExtensionKey {
            name: name.into(),
            type_id,
        };

        let eq_fn: fn(&dyn Any, &dyn Any) -> bool = if type_id == TypeId::of::<String>() {
            eq_for_type::<String>
        } else if type_id == TypeId::of::<u64>() {
            eq_for_type::<u64>
        } else if type_id == TypeId::of::<u32>() {
            eq_for_type::<u32>
        } else if type_id == TypeId::of::<i64>() {
            eq_for_type::<i64>
        } else if type_id == TypeId::of::<bool>() {
            eq_for_type::<bool>
        } else {
            |_, _| false
        };

        self.map.insert(
            ext_key,
            ExtensionEntry {
                value: Arc::new(value),
                eq_fn,
            },
        );
    }

    pub fn insert_eq<T: Any + Send + Sync + PartialEq + 'static>(&mut self, key: Key<T>, value: T) {
        let ext_key = ExtensionKey {
            name: Cow::Borrowed(key.name),
            type_id: TypeId::of::<T>(),
        };
        self.map.insert(
            ext_key,
            ExtensionEntry {
                value: Arc::new(value),
                eq_fn: eq_for_type::<T>,
            },
        );
    }

    pub fn get<T: Any + Send + Sync + 'static>(&self, key: Key<T>) -> Option<&T> {
        let ext_key = ExtensionKey {
            name: Cow::Borrowed(key.name),
            type_id: TypeId::of::<T>(),
        };
        self.map
            .get(&ext_key)
            .and_then(|entry| entry.value.downcast_ref::<T>())
    }

    pub fn get_arc<T: Any + Send + Sync + 'static>(&self, key: Key<T>) -> Option<Arc<T>> {
        let ext_key = ExtensionKey {
            name: Cow::Borrowed(key.name),
            type_id: TypeId::of::<T>(),
        };
        self.map
            .get(&ext_key)
            .and_then(|entry| Arc::clone(&entry.value).downcast::<T>().ok())
    }

    pub fn contains<T: Any + Send + Sync + 'static>(&self, key: Key<T>) -> bool {
        self.get::<T>(key).is_some()
    }

    pub fn remove<T: Any + Send + Sync + 'static>(&mut self, key: Key<T>) -> Option<Arc<T>> {
        let ext_key = ExtensionKey {
            name: Cow::Borrowed(key.name),
            type_id: TypeId::of::<T>(),
        };
        self.map
            .remove(&ext_key)
            .and_then(|entry| entry.value.downcast::<T>().ok())
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }
}

impl PartialEq for ProviderExtensions {
    fn eq(&self, other: &Self) -> bool {
        if self.map.len() != other.map.len() {
            return false;
        }
        for (k, entry) in &self.map {
            let Some(other_entry) = other.map.get(k) else {
                return false;
            };
            if Arc::ptr_eq(&entry.value, &other_entry.value) {
                continue;
            }
            if !(entry.eq_fn)(&*entry.value, &*other_entry.value) {
                return false;
            }
        }
        true
    }
}

impl Eq for ProviderExtensions {}

impl fmt::Debug for ProviderExtensions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProviderExtensions")
            .field(
                "keys",
                &self.map.keys().map(|k| &k.name).collect::<Vec<_>>(),
            )
            .finish()
    }
}

/// Type-indexed extension map passed to [`Scorer::score`](super::Scorer::score)
#[derive(Clone, Default)]
pub struct ScorerExtensions {
    map: HashMap<TypeId, Arc<dyn Any + Send + Sync>>,
}

impl ScorerExtensions {
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
        }
    }

    pub fn insert<T: Any + Send + Sync>(&mut self, value: T) {
        self.map.insert(TypeId::of::<T>(), Arc::new(value));
    }

    pub fn with<T: Any + Send + Sync>(mut self, value: T) -> Self {
        self.insert(value);
        self
    }

    pub fn get<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.map
            .get(&TypeId::of::<T>())
            .and_then(|v| v.downcast_ref::<T>())
    }

    pub fn get_arc<T: Any + Send + Sync>(&self) -> Option<Arc<T>> {
        self.map
            .get(&TypeId::of::<T>())
            .and_then(|v| Arc::clone(v).downcast::<T>().ok())
    }

    pub fn contains<T: Any + Send + Sync>(&self) -> bool {
        self.map.contains_key(&TypeId::of::<T>())
    }

    pub fn remove<T: Any + Send + Sync>(&mut self) -> Option<Arc<T>> {
        self.map
            .remove(&TypeId::of::<T>())
            .and_then(|v| v.downcast::<T>().ok())
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }
}

impl fmt::Debug for ScorerExtensions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ScorerExtensions")
            .field("len", &self.map.len())
            .finish()
    }
}
