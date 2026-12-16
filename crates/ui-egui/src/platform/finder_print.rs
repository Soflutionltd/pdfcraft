//! macOS delivers Finder's Print request separately from an ordinary file open.
//! Only the switch persists. AppKit hands batches to the main thread through a
//! process-local volatile domain (see finder_print.m), never a preferences file.
use std::collections::VecDeque;

use objc2_foundation::{NSArray, NSString, NSUserDefaults, ns_string};

use crate::PdfCraftApp;

pub(crate) fn enabled() -> bool {
    NSUserDefaults::standardUserDefaults().boolForKey(ns_string!("PdfCraftPrintFromFinder"))
}

pub(crate) fn set_enabled(value: bool) {
    NSUserDefaults::standardUserDefaults().setBool_forKey(value, ns_string!("PdfCraftPrintFromFinder"));
}

#[derive(Default)]
pub(crate) struct FinderPrint {
    batches: VecDeque<VecDeque<String>>,
    awaiting_confirmation: bool,
}

impl FinderPrint {
    fn receive(&mut self) {
        let defaults = NSUserDefaults::standardUserDefaults();
        let domain = ns_string!("PdfCraftPendingFinderPrint");
        if !defaults.volatileDomainNames().containsObject(domain) {
            return;
        }
        let pending = defaults.volatileDomainForName(domain);
        defaults.removeVolatileDomainForName(domain);
        let Some(batches) = pending.objectForKey(ns_string!("batches")).and_then(|object| object.downcast::<NSArray>().ok()) else {
            log::error!("Invalid Finder print queue");
            return;
        };
        for index in 0..batches.count() {
            let Ok(paths) = batches.objectAtIndex(index).downcast::<NSArray>() else {
                log::error!("Invalid Finder print batch");
                continue;
            };
            let batch = (0..paths.count())
                .map(|item| paths.objectAtIndex(item).downcast::<NSString>().map(|path| path.to_string()))
                .collect::<Result<VecDeque<_>, _>>();
            match batch {
                Ok(files) => self.enqueue(files),
                Err(_) => log::error!("Invalid Finder print file name"),
            }
        }
    }

    pub(crate) fn enqueue(&mut self, files: VecDeque<String>) {
        self.batches.push_back(files);
    }

    pub(crate) fn confirmed(&mut self) {
        self.awaiting_confirmation = false;
    }

    // Only advance after both the file and its dialog are finished. A closed
    // dialog without a positive answer cancels that selection, not later events.
    fn next_file(&mut self) -> Option<String> {
        if self.awaiting_confirmation {
            self.batches.pop_front();
            self.awaiting_confirmation = false;
        }
        while let Some(batch) = self.batches.front_mut() {
            if let Some(path) = batch.pop_front() {
                self.awaiting_confirmation = true;
                return Some(path);
            }
            self.batches.pop_front();
        }
        None
    }
}

impl PdfCraftApp {
    pub(crate) fn process_finder_print(&mut self, ctx: &egui::Context) {
        if self.modal_open() || self.picks_pending() || !self.pending_opens.is_empty() {
            return;
        }
        self.finder_print.receive();
        let Some(path) = self.finder_print.next_file() else { return };
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        // Keep the command attached to this exact file across loading and
        // password prompts, even if a different tab was active when it arrived.
        self.open_path_then(ctx, &path, Some("print.dialog"));
    }
}

#[cfg(test)]
mod tests {
    use super::FinderPrint;

    #[test]
    fn only_a_confirmed_job_advances_to_the_next_file() {
        let mut queue = FinderPrint::default();
        queue.batches.push_back(["one", "two", "three"].map(String::from).into());
        queue.batches.push_back(["later"].map(String::from).into());
        assert_eq!(queue.next_file().as_deref(), Some("one"));
        queue.confirmed();
        assert_eq!(queue.next_file().as_deref(), Some("two"));
        assert_eq!(queue.next_file().as_deref(), Some("later"));
        assert_eq!(queue.next_file(), None);
    }
}
