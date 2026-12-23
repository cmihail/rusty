use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// A delayed action that is dropped when cancelled or armed again.
#[derive(Clone, Default)]
pub struct PendingTrigger(Rc<RefCell<Option<glib::SourceId>>>);

impl PendingTrigger {
    pub fn arm(&self, delay: Duration, action: impl FnOnce() + 'static) {
        self.cancel();
        let pending = self.0.clone();
        let source = glib::timeout_add_local_once(delay, move || {
            pending.take();
            action();
        });
        self.0.replace(Some(source));
    }

    pub fn cancel(&self) {
        if let Some(source) = self.0.take() {
            source.remove();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn run_main_loop_for(duration: Duration) {
        let start = Instant::now();
        while start.elapsed() < duration {
            glib::MainContext::default().iteration(false);
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    // One test, because timers always use the default main context and only one
    // thread at a time can own it.
    #[test]
    fn only_the_latest_uncancelled_trigger_fires() {
        let context = glib::MainContext::default();
        let _guard = context.acquire().expect("own the main context");
        let pending = PendingTrigger::default();
        let fired = Rc::new(RefCell::new(Vec::new()));
        let arm = |name: &'static str| {
            let fired = fired.clone();
            pending.arm(Duration::from_millis(20), move || {
                fired.borrow_mut().push(name)
            });
        };

        arm("left early");
        pending.cancel();
        arm("replaced");
        arm("returned");
        run_main_loop_for(Duration::from_millis(100));
        assert_eq!(*fired.borrow(), ["returned"]);

        pending.cancel();
        arm("second visit");
        run_main_loop_for(Duration::from_millis(100));
        assert_eq!(*fired.borrow(), ["returned", "second visit"]);
    }
}
