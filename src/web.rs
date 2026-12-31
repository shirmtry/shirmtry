use super::*;
use std::{cell::RefCell, fmt::Write};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{Document, Event, EventTarget, HtmlElement, HtmlInputElement, PointerEvent, Window};
fn window() -> Window {
    web_sys::window().unwrap_throw()
}
fn document() -> Document {
    window().document().unwrap_throw()
}
fn el(id: &str) -> HtmlElement {
    document()
        .get_element_by_id(id)
        .unwrap_throw()
        .unchecked_into()
}
fn listen(target: &EventTarget, kind: &str, handler: impl FnMut(Event) + 'static) {
    let callback = Closure::wrap(Box::new(handler) as Box<dyn FnMut(Event)>);
    target
        .add_event_listener_with_callback(kind, callback.as_ref().unchecked_ref())
        .unwrap_throw();
    // Every listener lives for the page lifetime. Redrawing a board adds none.
    callback.forget();
}
fn style(node: &HtmlElement, key: &str, value: &str) {
    let _ = node.style().set_property(key, value);
}
fn checks() -> Vec<HtmlInputElement> {
    let list = document()
        .query_selector_all("input[type=checkbox]")
        .unwrap_throw();
    (0..list.length())
        .filter_map(|i| list.get(i))
        .map(|item| item.unchecked_into())
        .collect()
}
fn show_progress() {
    let boxes = checks();
    let total = boxes.len();
    let done = boxes.iter().filter(|b| b.checked()).count();
    let pct = progress(done, total);
    el("progressText").set_inner_text(&format!("{pct}% ({done}/{total})"));
    style(&el("bar"), "width", &format!("{pct}%"));
}
fn save(input: &HtmlInputElement) {
    if let Ok(Some(store)) = window().local_storage() {
        let _ = store.set_item(
            &format!("huy-task-{}", input.id()),
            &input.checked().to_string(),
        );
    }
}
fn checklist() {
    let store = window().local_storage().ok().flatten();
    for input in checks() {
        if let Some(value) = store.as_ref().and_then(|s| {
            s.get_item(&format!("huy-task-{}", input.id()))
                .ok()
                .flatten()
        }) {
            input.set_checked(value == "true")
        }
        listen(&input, "change", |e| {
            let input = e
                .target()
                .unwrap_throw()
                .unchecked_into::<HtmlInputElement>();
            save(&input);
            show_progress()
        });
    }
    listen(&el("reset"), "click", |_| {
        for input in checks() {
            input.set_checked(false);
            save(&input)
        }
        show_progress()
    });
    listen(&el("print"), "click", |_| {
        let _ = window().print();
    });
    show_progress();
}
struct Drag {
    slot: usize,
    pointer: i32,
    left: f64,
    top: f64,
    original: HtmlElement,
    copy: HtmlElement,
}
impl Drag {
    fn position(&self, e: &PointerEvent) -> (i32, i32) {
        let x = f64::from(e.client_x()) - self.left;
        let y = f64::from(e.client_y()) - self.top;
        style(&self.copy, "left", &format!("{x}px"));
        style(&self.copy, "top", &format!("{y}px"));
        let rect = el("game-board").get_bounding_client_rect();
        let cell = rect.width() / SIDE as f64;
        let snap = |v: f64| (v / cell + 0.5).floor() as i32;
        (snap(y - rect.top()), snap(x - rect.left()))
    }
}
#[derive(Default)]
struct Game {
    board: Board,
    drag: Option<Drag>,
}
thread_local! {static GAME:RefCell<Game>=RefCell::new(Game::default());}
fn slot(i: usize) -> HtmlElement {
    el(&format!("slot-{i}"))
}
fn random(n: usize) -> usize {
    (js_sys::Math::random() * n as f64) as usize
}
impl Game {
    fn restart(&mut self) {
        self.cancel();
        self.board = Board::default();
        style(&el("game-over"), "display", "none");
        self.show_board();
        self.deal();
    }
    fn deal(&mut self) {
        for (i, hand) in self.board.hand.iter_mut().enumerate() {
            let shape = random(SHAPES.len());
            let color = random(COLORS.len());
            *hand = Some(Piece { shape, color });
            let rows = SHAPES[shape];
            let mut grid = format!(
                r#"<div class="piece-grid" style="grid-template-columns:repeat({},20px);grid-template-rows:repeat({},20px)">"#,
                rows[0].len(),
                rows.len()
            );
            for bit in rows.iter().flat_map(|r| r.bytes()) {
                if bit == b'1' {
                    write!(
                        grid,
                        r#"<div class="piece-cell filled" style="background-color:{}"></div>"#,
                        COLORS[color]
                    )
                    .unwrap_throw();
                } else {
                    grid.push_str(r#"<div class="piece-cell"></div>"#)
                }
            }
            grid.push_str("</div>");
            slot(i).set_inner_html(&grid);
        }
        self.check_end();
    }
    fn check_end(&self) {
        if self.board.blocked() {
            el("final-score").set_inner_text(&self.board.score.to_string());
            style(&el("game-over"), "display", "flex")
        }
    }
    fn show_board(&self) {
        let mut html = String::new();
        for (r, row) in self.board.cells.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                let attrs = match cell {
                    Some(k) => format!(
                        r#"class="cell filled" style="background-color:{}""#,
                        COLORS[*k]
                    ),
                    None => r#"class="cell""#.to_owned(),
                };
                write!(
                    html,
                    r#"<div id="cell-{r}-{c}" data-row="{r}" data-col="{c}" {attrs}></div>"#
                )
                .unwrap_throw();
            }
        }
        el("game-board").set_inner_html(&html);
        el("score").set_inner_text(&self.board.score.to_string());
    }
    fn start(&mut self, i: usize, e: &PointerEvent) {
        if self.drag.is_some() || self.board.hand[i].is_none() || e.button() != 0 {
            return;
        }
        let Some(target) = e
            .target()
            .and_then(|node| node.dyn_into::<HtmlElement>().ok())
        else {
            return;
        };
        let Some(grid) = target.closest(".piece-grid").ok().flatten() else {
            return;
        };
        e.prevent_default();
        let original: HtmlElement = grid.unchecked_into();
        let rect = original.get_bounding_client_rect();
        let copy: HtmlElement = original
            .clone_node_with_deep(true)
            .unwrap_throw()
            .unchecked_into();
        copy.set_class_name("piece-grid dragging-piece");
        document()
            .body()
            .unwrap_throw()
            .append_child(&copy)
            .unwrap_throw();
        style(&original, "opacity", "0.2");
        let drag = Drag {
            slot: i,
            pointer: e.pointer_id(),
            left: f64::from(e.client_x()) - rect.left(),
            top: f64::from(e.client_y()) - rect.top(),
            original,
            copy,
        };
        drag.position(e);
        self.drag = Some(drag);
    }
    fn clear_highlights() {
        let nodes = document()
            .query_selector_all(".cell.preview")
            .unwrap_throw();
        for i in 0..nodes.length() {
            let cell: HtmlElement = nodes.get(i).unwrap_throw().unchecked_into();
            cell.set_class_name("cell");
        }
    }
    fn cancel(&mut self) {
        if let Some(d) = self.drag.take() {
            d.copy.remove();
            style(&d.original, "opacity", "1");
            Self::clear_highlights()
        }
    }
    fn drag_event(&mut self, e: &PointerEvent) {
        let Some(d) = self.drag.as_ref().filter(|d| d.pointer == e.pointer_id()) else {
            return;
        };
        let i = d.slot;
        let (r, c) = d.position(e);
        Self::clear_highlights();
        match e.type_().as_str() {
            "pointermove" => {
                if let Some(p) = self.board.hand[i].filter(|&p| self.board.fits(p, r, c)) {
                    for (y, x) in p.cells(r as usize, c as usize) {
                        el(&format!("cell-{y}-{x}")).set_class_name("cell preview");
                    }
                }
            }
            "pointerup" => {
                self.cancel();
                if !self.board.place(i, r, c) {
                    return;
                }
                slot(i).set_inner_html("");
                self.show_board();
                if self.board.hand.iter().all(Option::is_none) {
                    let cb = Closure::once_into_js(|| GAME.with_borrow_mut(Game::deal));
                    window()
                        .set_timeout_with_callback_and_timeout_and_arguments_0(
                            cb.unchecked_ref(),
                            300,
                        )
                        .unwrap_throw();
                } else {
                    self.check_end()
                }
            }
            _ => self.cancel(),
        }
    }
}
#[wasm_bindgen(start)]
pub fn start() {
    if document().get_element_by_id("game-board").is_none() {
        checklist();
        return;
    }
    for i in 0..3 {
        listen(&slot(i), "pointerdown", move |e| {
            GAME.with_borrow_mut(|game| game.start(i, e.unchecked_ref()))
        })
    }
    for kind in ["pointermove", "pointerup", "pointercancel"] {
        listen(&document(), kind, |e| {
            GAME.with_borrow_mut(|game| game.drag_event(e.unchecked_ref()))
        })
    }
    listen(&window(), "blur", |_| GAME.with_borrow_mut(Game::cancel));
    listen(&el("restart"), "click", |_| {
        GAME.with_borrow_mut(Game::restart)
    });
    GAME.with_borrow_mut(Game::restart);
}
