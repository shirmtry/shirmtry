"""Compare the original pages with the packaged Rust/Wasm pages in Chromium."""

from contextlib import contextmanager
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread
import os

from playwright.sync_api import sync_playwright

root = Path(__file__).resolve().parents[1]
baseline = root / "tests" / "original"


@contextmanager
def web(path):
    class Handler(SimpleHTTPRequestHandler):
        def log_message(self, *args):
            pass

    with ThreadingHTTPServer(
        ("127.0.0.1", 0), partial(Handler, directory=str(path))
    ) as server:
        worker = Thread(target=server.serve_forever, daemon=True)
        worker.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}"
        finally:
            server.shutdown()
            worker.join()


@contextmanager
def page(viewport=(1280, 850)):
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=os.getenv("CHROMIUM_PATH"))
        pg = browser.new_page(viewport={"width": viewport[0], "height": viewport[1]})
        errors = []
        pg.set_default_timeout(7000)
        pg.on("pageerror", lambda e: errors.append(str(e)))
        pg.route(
            "**/*",
            lambda route: route.continue_()
            if route.request.url.startswith(("file:", "http://127.0.0.1:"))
            else route.abort(),
        )
        try:
            yield pg
        finally:
            browser.close()
        assert not errors, errors


def puzzle(url, tile, viewport):
    with page(viewport=viewport) as pg:
        pg.add_init_script(f"Math.random=()=>{tile / 14 + 0.001};")
        pg.goto(url)
        pg.wait_for_selector("#slot-0 .piece-cell")
        assert (
            pg.locator(".cell").count() == 64
            and pg.locator(".piece-slot .piece-grid").count() == 3
        )

        def data():
            return pg.evaluate(
                """()=>[document.querySelector('#score').innerText,[...document.querySelectorAll('.cell.filled')].map(x=>[x.dataset.row,x.dataset.col,x.style.backgroundColor]),document.querySelectorAll('.piece-slot .piece-grid').length,getComputedStyle(document.querySelector('#game-over')).display]"""
            )

        log = [data()]

        def drag(slot, r, c):
            locator = pg.locator(f"#slot-{slot} .piece-grid")
            locator.wait_for()
            box = locator.bounding_box()
            grid = pg.locator("#game-board").bounding_box()
            s = grid["width"] / 8
            pg.mouse.move(box["x"] + 7, box["y"] + 7)
            pg.mouse.down()
            pg.mouse.move(grid["x"] + c * s + 7, grid["y"] + r * s + 7, steps=3)
            assert pg.locator(".dragging-piece").count() == 1
            pg.mouse.up()
            assert pg.locator(".dragging-piece").count() == 0
            log.append(data())

        drag(0, 0, 0)
        drag(1, 0, 0)
        assert log[1] == log[2]
        if tile == 0:
            for i in range(1, 8):
                drag(i % 3, 0, i)
            assert log[-1][0] == "18" and not log[-1][1]
        else:
            drag(1, 0, 3)
            drag(2, 3, 0)
            drag(0, 3, 3)
            assert (
                log[-1][3] == "flex" and pg.locator("#final-score").inner_text() == "36"
            )
            pg.locator("#game-over button").click()
            log.append(data())
            assert log[0] == log[-1]
        return log


def tasks(url):
    with page(viewport=(390, 844)) as pg:
        pg.add_init_script("window.print=()=>window.printed=true")
        pg.goto(url)

        def snap():
            return pg.evaluate(
                """()=>[document.getElementById('progressText').innerText,document.getElementById('bar').style.width,document.querySelectorAll('input:checked').length,localStorage.getItem('huy-task-a1')]"""
            )

        result = [snap()]
        pg.locator("#a1").check()
        pg.locator("#a25").check()
        result.append(snap())
        pg.reload()
        result.append(snap())
        assert result[1] == result[2] == ["8% (2/25)", "8%", 2, "true"]
        pg.locator("#reset").click()
        result.append(snap())
        assert result[-1] == ["0% (0/25)", "0%", 0, "false"]
        pg.locator("button:not(#reset)").first.click()
        assert pg.evaluate("window.printed")
        return result


with web(baseline) as a, web(root) as b:
    for tile, view in [(0, (1280, 850)), (8, (390, 844))]:
        left = puzzle(a + "/index.html", tile, view)
        assert (
            left
            == puzzle(b + "/index.html", tile, view)
            == puzzle((root / "index.html").as_uri(), tile, view)
        )
        print("Puzzle matched", tile, len(left))
    assert (
        tasks(a + "/task.html")
        == tasks(b + "/task.html")
        == tasks((root / "task.html").as_uri())
    )
    print("Checklist matched")
    with page() as pg:
        pg.add_init_script(
            'Object.defineProperty(window,"localStorage",{get(){throw new Error("denied")}})'
        )
        pg.goto(b + "/task.html")
        pg.locator("#a5").check()
        assert pg.locator("#progressText").inner_text() == "4% (1/25)"
    print("Storage fallback passed")
    with page(viewport=(375, 812)) as pg:
        pg.add_init_script("Math.random=()=>0")
        pg.goto(b + "/index.html")
        tile = pg.locator("#slot-0 .piece-grid")
        for event in ["pointercancel", "blur"]:
            tile.dispatch_event(
                "pointerdown", {"pointerId": 7, "clientX": 1, "clientY": 1, "button": 0}
            )
            pg.locator("body").dispatch_event("pointermove", {"pointerId": 19})
            assert pg.locator(".dragging-piece").count() == 1
            if event == "pointercancel":
                pg.locator("body").dispatch_event(event, {"pointerId": 7})
            else:
                pg.evaluate('window.dispatchEvent(new Event("blur"))')
            assert pg.locator(".dragging-piece,.cell.preview,.cell.filled").count() == 0
            assert tile.evaluate("node=>node.style.opacity") == "1"
    print("Pointer cancellation and focus loss passed")
print("Verified")
