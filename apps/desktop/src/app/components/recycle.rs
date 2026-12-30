//! Recycle Bin actions: restore, purge and empty.

use std::path::Path;

use gpui::{
    AppContext, ClickEvent, Context, Div, FontWeight, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, div, prelude::*, px, rgb, rgba,
};

use crate::app::{ExplorerApp, RecycleConfirm};
use crate::icons;
use crate::state::format_bytes;
use crate::{theme, ui};

impl ExplorerApp {
    /// True while the Recycle Bin pseudo folder is the open location.
    pub(crate) fn recycle_view(&self) -> bool {
        dfe_vfs::is_recycle_path(&self.current_path())
    }

    /// Put every selected recycled item back where it came from.
    pub(crate) fn restore_selection(&mut self, cx: &mut Context<Self>) {
        let paths = self.pane().selection.clone();
        if paths.is_empty() {
            return;
        }
        let mut restored = 0usize;
        let mut last = String::new();
        let mut failures = Vec::new();
        for path in &paths {
            match dfe_vfs::restore_recycled(path) {
                Ok(destination) => {
                    restored += 1;
                    last = destination;
                }
                Err(error) => failures.push(error),
            }
        }
        self.notice = Some(match failures.first() {
            None if restored == 1 => format!("Restored to {last}"),
            None => format!("Restored {restored} item(s)"),
            Some(error) => format!("Restored {restored}, {} failed: {error}", failures.len()),
        });
        self.reload_recycle(cx);
    }

    /// Ask before deleting the selected items for good.
    pub(crate) fn request_purge_selection(&mut self, cx: &mut Context<Self>) {
        if self.pane().selection.is_empty() {
            return;
        }
        self.recycle_confirm = Some(RecycleConfirm::Purge);
        cx.notify();
    }

    /// Ask before wiping the whole bin.
    pub(crate) fn request_empty_recycle(&mut self, cx: &mut Context<Self>) {
        self.recycle_confirm = Some(RecycleConfirm::Empty);
        cx.notify();
    }

    /// Ask before deleting the selection without going through the bin.
    pub(crate) fn request_permanent_delete(&mut self, cx: &mut Context<Self>) {
        if self.pane().selection.is_empty() {
            return;
        }
        if self.recycle_view() {
            self.request_purge_selection(cx);
            return;
        }
        if self.read_only_here(cx) {
            return;
        }
        self.recycle_confirm = Some(RecycleConfirm::Permanent);
        cx.notify();
    }

    /// Run whichever destructive action the prompt is asking about.
    pub(crate) fn confirm_recycle(&mut self, cx: &mut Context<Self>) {
        match self.recycle_confirm.take() {
            Some(RecycleConfirm::Purge) => self.purge_selection(cx),
            Some(RecycleConfirm::Empty) => self.empty_recycle_now(cx),
            Some(RecycleConfirm::Permanent) => self.delete_permanently_now(cx),
            None => {}
        }
    }

    /// Delete the selected files and folders for good, after the prompt.
    fn delete_permanently_now(&mut self, cx: &mut Context<Self>) {
        let paths = self.pane().selection.clone();
        if paths.is_empty() {
            return;
        }
        let index = self.selected_index().unwrap_or(0);
        let mut deleted = 0usize;
        let mut failed = 0usize;
        let mut first_error = String::new();
        for path in &paths {
            match dfe_vfs::remove_path(Path::new(path)) {
                Ok(()) => deleted += 1,
                Err(error) => {
                    failed += 1;
                    if first_error.is_empty() {
                        first_error = error.to_string();
                    }
                }
            }
        }
        self.scan_cache.clear();
        let _ = self.tab_mut().load();
        self.refresh_visible();
        let left = self.pane().visible.len();
        if left == 0 {
            self.clear_selection();
        } else {
            self.select_only(index.min(left - 1));
        }
        self.notice = Some(if failed == 0 {
            format!("Deleted {deleted} item(s) permanently")
        } else {
            format!("Deleted {deleted}, {failed} failed: {first_error}")
        });
        cx.notify();
    }

    pub(crate) fn dismiss_recycle_confirm(&mut self, cx: &mut Context<Self>) {
        self.recycle_confirm = None;
        cx.notify();
    }

    pub(crate) fn recycle_confirm_modal(&mut self, cx: &mut Context<Self>) -> Stateful<Div> {
        let Some(kind) = self.recycle_confirm else {
            return div().id("recycle-confirm-empty");
        };
        let (title, body, action) = match kind {
            RecycleConfirm::Purge => {
                let count = self.pane().selection.len();
                (
                    if count == 1 {
                        "Delete this item permanently?".to_string()
                    } else {
                        format!("Delete {count} items permanently?")
                    },
                    "It will not go to the Recycle Bin and cannot be recovered.".to_string(),
                    "Delete permanently",
                )
            }
            RecycleConfirm::Permanent => {
                let count = self.pane().selection.len();
                (
                    if count == 1 {
                        "Delete this item permanently?".to_string()
                    } else {
                        format!("Delete {count} items permanently?")
                    },
                    "It will not go to the Recycle Bin and cannot be recovered.".to_string(),
                    "Delete permanently",
                )
            }
            RecycleConfirm::Empty => {
                let (count, bytes) = self
                    .tab()
                    .listing
                    .as_ref()
                    .map(|listing| {
                        let bytes: u64 = listing
                            .entries
                            .iter()
                            .filter(|entry| entry.kind == dfe_core::EntryKind::File)
                            .map(|entry| entry.size)
                            .sum();
                        (listing.entries.len(), bytes)
                    })
                    .unwrap_or((0, 0));
                (
                    "Empty the Recycle Bin?".to_string(),
                    format!(
                        "{count} item(s), {}, will be deleted for good and cannot be recovered.",
                        format_bytes(bytes)
                    ),
                    "Empty Recycle Bin",
                )
            }
        };
        div()
            .id("recycle-confirm-scrim")
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .size_full()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(theme::scrim()))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.dismiss_recycle_confirm(cx);
            }))
            .child(
                div()
                    .id("recycle-confirm-panel")
                    .w(px(450.))
                    .rounded(px(theme::RADIUS_XL))
                    .border_1()
                    .border_color(rgba(theme::border_strong()))
                    .bg(rgb(theme::popover()))
                    .shadow_lg()
                    .p_5()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.stop_propagation()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .size(px(32.))
                                    .rounded(px(theme::RADIUS_SM))
                                    .bg(rgb(theme::folder_rose()))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icons::icon(
                                        icons::TRASH_2,
                                        16.,
                                        theme::on_folder_rose(),
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(theme::FONT_HEADLINE))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::text()))
                                    .child(title),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(theme::FONT_UI))
                            .text_color(rgb(theme::muted()))
                            .child(body),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .pt_2()
                            .child(div().flex_1())
                            .child(
                                ui::pill_button("recycle-confirm-cancel", "Cancel", icons::X)
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.dismiss_recycle_confirm(cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("recycle-confirm-go")
                                    .h(px(28.))
                                    .px_2()
                                    .rounded(px(theme::RADIUS_SM))
                                    .border_1()
                                    .border_color(rgba((theme::rose() << 8) | 0x55))
                                    .bg(rgba((theme::rose() << 8) | 0x12))
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .cursor_pointer()
                                    .text_size(px(theme::FONT_UI))
                                    .text_color(rgb(theme::rose()))
                                    .hover(|style| style.bg(rgba((theme::rose() << 8) | 0x22)))
                                    .active(|style| style.opacity(0.8))
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.confirm_recycle(cx);
                                    }))
                                    .child(icons::icon(icons::TRASH_2, 13., theme::rose()))
                                    .child(action),
                            ),
                    ),
            )
    }

    /// Delete the selected recycled items for good.
    fn purge_selection(&mut self, cx: &mut Context<Self>) {
        let paths = self.pane().selection.clone();
        if paths.is_empty() {
            return;
        }
        let mut removed = 0usize;
        let mut failed = 0usize;
        for path in &paths {
            match dfe_vfs::purge_recycled(path) {
                Ok(()) => removed += 1,
                Err(_) => failed += 1,
            }
        }
        self.notice = Some(if failed == 0 {
            format!("Deleted {removed} item(s) permanently")
        } else {
            format!("Deleted {removed}, {failed} failed")
        });
        self.reload_recycle(cx);
    }

    pub(crate) fn empty_recycle_now(&mut self, cx: &mut Context<Self>) {
        if self.recycle_task.is_some() {
            return;
        }
        self.notice = Some("Emptying the Recycle Bin…".to_string());
        cx.notify();
        self.recycle_task = Some(cx.spawn(async move |this, cx| {
            let emptied = cx
                .background_spawn(async { dfe_vfs::empty_recycle_bin() })
                .await;
            this.update(cx, |this, cx| {
                this.recycle_task = None;
                this.notice = Some(if emptied {
                    "Recycle Bin emptied".to_string()
                } else {
                    "Could not empty the Recycle Bin".to_string()
                });
                this.reload_recycle(cx);
            })
            .ok();
        }));
    }

    /// Opening a recycled row restores it first, the way Explorer does.
    pub(crate) fn open_recycled(&mut self, entry: dfe_core::EntryInfo, cx: &mut Context<Self>) {
        match dfe_vfs::restore_recycled(&entry.path) {
            Ok(destination) => {
                self.notice = Some(format!("Restored to {destination}"));
                if entry.kind == dfe_core::EntryKind::File {
                    crate::app::open_path(&destination);
                }
            }
            Err(error) => self.notice = Some(error),
        }
        self.reload_recycle(cx);
    }

    fn reload_recycle(&mut self, cx: &mut Context<Self>) {
        self.scan_cache.clear();
        let _ = self.tab_mut().load();
        self.clear_selection();

        self.refresh_visible();
        cx.notify();
    }
}
