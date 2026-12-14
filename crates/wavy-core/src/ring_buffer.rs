use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

/// A lock-free, bounded single-producer single-consumer (SPSC) ring buffer
/// designed for real-time audio callbacks without heap allocations.
pub struct RingBuffer<T> {
    buffer: Box<[UnsafeCell<T>]>,
    capacity: usize,
    head: AtomicUsize,
    tail: AtomicUsize,
    dropped: AtomicU64,
}

unsafe impl<T: Send> Send for RingBuffer<T> {}
unsafe impl<T: Send> Sync for RingBuffer<T> {}

/// Producer handle for pushing samples into the ring buffer.
pub struct Producer<T> {
    inner: Arc<RingBuffer<T>>,
}

/// Consumer handle for popping samples from the ring buffer.
pub struct Consumer<T> {
    inner: Arc<RingBuffer<T>>,
}

impl<T: Copy + Default> RingBuffer<T> {
    /// Creates a new bounded ring buffer with the given capacity (rounded up to at least 2)
    /// and returns a `(Producer, Consumer)` pair.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(capacity: usize) -> (Producer<T>, Consumer<T>) {
        let cap = capacity.max(2);
        let mut vec = Vec::with_capacity(cap);
        for _ in 0..cap {
            vec.push(UnsafeCell::new(T::default()));
        }
        let inner = Arc::new(Self {
            buffer: vec.into_boxed_slice(),
            capacity: cap,
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            dropped: AtomicU64::new(0),
        });
        (
            Producer {
                inner: Arc::clone(&inner),
            },
            Consumer { inner },
        )
    }
}

impl<T: Copy> Producer<T> {
    /// Attempts to push a slice of items without blocking.
    /// If the buffer is full, excess items are dropped and counted.
    /// Returns the number of items actually written.
    pub fn push_slice(&self, items: &[T]) -> usize {
        let head = self.inner.head.load(Ordering::Relaxed);
        let tail = self.inner.tail.load(Ordering::Acquire);
        let cap = self.inner.capacity;

        let used = head.wrapping_sub(tail);
        let free = cap - 1 - used;
        let to_write = items.len().min(free);

        if to_write < items.len() {
            let overflow = (items.len() - to_write) as u64;
            self.inner.dropped.fetch_add(overflow, Ordering::Relaxed);
        }

        for (i, &item) in items.iter().take(to_write).enumerate() {
            let idx = (head + i) % cap;
            unsafe {
                *self.inner.buffer[idx].get() = item;
            }
        }

        self.inner
            .head
            .store(head.wrapping_add(to_write), Ordering::Release);
        to_write
    }

    /// Returns total number of dropped items due to buffer overflow.
    pub fn dropped_count(&self) -> u64 {
        self.inner.dropped.load(Ordering::Relaxed)
    }
}

impl<T: Copy> Consumer<T> {
    /// Pops up to `out.len()` available items into `out` without blocking.
    /// Returns the number of items read.
    pub fn pop_slice(&self, out: &mut [T]) -> usize {
        let tail = self.inner.tail.load(Ordering::Relaxed);
        let head = self.inner.head.load(Ordering::Acquire);
        let cap = self.inner.capacity;

        let available = head.wrapping_sub(tail);
        let to_read = out.len().min(available);

        for (i, slot) in out.iter_mut().take(to_read).enumerate() {
            let idx = (tail + i) % cap;
            unsafe {
                *slot = *self.inner.buffer[idx].get();
            }
        }

        self.inner
            .tail
            .store(tail.wrapping_add(to_read), Ordering::Release);
        to_read
    }

    /// Drains all currently available items into `out` (appending up to `max_items`).
    pub fn drain_into(&self, out: &mut Vec<T>, max_items: usize) -> usize {
        let tail = self.inner.tail.load(Ordering::Relaxed);
        let head = self.inner.head.load(Ordering::Acquire);
        let cap = self.inner.capacity;

        let available = head.wrapping_sub(tail).min(max_items);
        out.reserve(available);
        for i in 0..available {
            let idx = (tail + i) % cap;
            let val = unsafe { *self.inner.buffer[idx].get() };
            out.push(val);
        }

        self.inner
            .tail
            .store(tail.wrapping_add(available), Ordering::Release);
        available
    }

    /// Returns the number of items currently available to read.
    pub fn available(&self) -> usize {
        let head = self.inner.head.load(Ordering::Acquire);
        let tail = self.inner.tail.load(Ordering::Relaxed);
        head.wrapping_sub(tail)
    }

    /// Returns total number of dropped items due to buffer overflow.
    pub fn dropped_count(&self) -> u64 {
        self.inner.dropped.load(Ordering::Relaxed)
    }

    /// Clears all buffered items.
    pub fn clear(&self) {
        let head = self.inner.head.load(Ordering::Acquire);
        self.inner.tail.store(head, Ordering::Release);
    }
}
