// SPDX-License-Identifier: AGPL-3.0-only
//! Paginated release changelog card shared by emulator launchers.

use emu_launcher_core::changelog::CommitEntry;
use gpui::{prelude::*, *};

use crate::{components::*, theme::Theme};

/// Renders a paginated changelog card with header actions, scrollable commit rows,
/// and page navigation controls.
#[allow(clippy::too_many_arguments)]
pub fn changelog_card<V: 'static>(
    t: &Theme,
    branch: &str,
    commits: &[CommitEntry],
    page: usize,
    per_page: usize,
    scroll: &ScrollHandle,
    header_actions: Vec<AnyElement>,
    on_page: impl Fn(&mut V, usize, &mut Context<V>) + Clone + 'static,
    cx: &mut Context<V>,
) -> Div {
    let per_page = per_page.max(1);
    let total = commits.len();
    let total_pages = total.div_ceil(per_page).max(1);
    let page = page.min(total_pages - 1);
    let start = page * per_page;
    let end = (start + per_page).min(total);

    let mut list = div()
        .id("changelog-list")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(scroll)
        .on_scroll_wheel(cx.listener(|_, _, _, cx| cx.notify()))
        .p(px(8.))
        .flex()
        .flex_col()
        .gap(px(6.));

    if commits.is_empty() {
        list = list.child(
            div()
                .p(px(4.))
                .text_size(px(12.))
                .text_color(rgb(t.text_muted))
                .child("No Git history or bundled release changelog found next to the launcher."),
        );
    }

    for commit in &commits[start..end] {
        list = list.child(
            list_row(t)
                .flex_none()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(commit_badge(t, &commit.kind, &commit.scope))
                        .child(div().flex_1())
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(t.text_muted))
                                .child(commit.date.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(t.link))
                                .underline()
                                .child(commit.hash.clone()),
                        ),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(t.text_main))
                        .child(commit.summary.clone()),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(t.text_muted))
                        .child(format!("by {}", commit.author)),
                ),
        );
    }

    let on_prev = on_page.clone();
    let prev_scroll = scroll.clone();
    let mut pager = div().flex().items_center().gap(px(4.)).child(
        page_button(t, "page-prev", "\u{2039}", false, page == 0).on_click(cx.listener(
            move |view, _, _, cx| {
                if page > 0 {
                    prev_scroll.set_offset(point(px(0.), px(0.)));
                    on_prev(view, page - 1, cx);
                }
            },
        )),
    );

    for (slot, entry) in page_window(page, total_pages).into_iter().enumerate() {
        pager = pager.child(match entry {
            Some(target) => {
                let on_target = on_page.clone();
                let target_scroll = scroll.clone();
                page_button(
                    t,
                    ("page", target),
                    (target + 1).to_string(),
                    target == page,
                    false,
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    target_scroll.set_offset(point(px(0.), px(0.)));
                    on_target(view, target, cx);
                }))
            }
            None => page_button(t, ("page-gap", slot), "\u{2026}", false, true),
        });
    }

    let next_scroll = scroll.clone();
    pager = pager.child(
        page_button(t, "page-next", "\u{203A}", false, page + 1 >= total_pages).on_click(
            cx.listener(move |view, _, _, cx| {
                if page + 1 < total_pages {
                    next_scroll.set_offset(point(px(0.), px(0.)));
                    on_page(view, page + 1, cx);
                }
            }),
        ),
    );

    let mut header = card_header(t, "RELEASE CHANGELOG")
        .child(
            div()
                .text_size(px(11.5))
                .text_color(rgb(t.text_muted))
                .child(format!("({branch}, {total})")),
        )
        .child(div().flex_1());
    for action in header_actions {
        header = header.child(action);
    }

    card(t)
        .flex_1()
        .min_w_0()
        .h_full()
        .child(header)
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_row()
                .child(list)
                .child(vertical_scrollbar(t, "changelog-scrollbar", scroll.clone())),
        )
        .child(
            div()
                .flex_none()
                .h(px(36.))
                .px(px(10.))
                .bg(rgb(t.bg_card_alt))
                .border_t_1()
                .border_color(rgb(t.border))
                .flex()
                .items_center()
                .justify_between()
                .child(pager)
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(rgb(t.text_muted))
                        .child(format!(
                            "Page {}/{total_pages}  \u{2022}  {total} changes",
                            page + 1
                        )),
                ),
        )
}
