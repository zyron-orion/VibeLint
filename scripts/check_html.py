"""Run with Python Playwright after building the standalone example reports."""
import os
from pathlib import Path

from playwright.sync_api import sync_playwright

with sync_playwright() as playwright:
    browser = playwright.chromium.launch(executable_path=os.environ.get("CHROMIUM"))
    for name, total in [("scan-polyglot", 12), ("diff-demo", 2)]:
        page = browser.new_page(offline=True, locale="en-US")
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.set_content(Path(f"docs/examples/{name}.html").read_text(encoding="utf-8"))
        rows = page.locator("tr.finding")
        assert rows.count() == total
        for width in (390, 768, 1440):
            page.set_viewport_size(dict(width=width, height=900))
            assert page.evaluate("document.documentElement.scrollWidth") <= width
        page.keyboard.press("/")
        assert page.locator("#q").evaluate("e => document.activeElement === e")
        page.fill("#q", "zzzzzzzzz")
        page.wait_for_function('!document.querySelector("tr.finding")')
        page.click("#reset")
        page.wait_for_function('document.querySelector("tr.finding")')
        assert rows.count() == total
        if page.locator(".bar-row").count():
            page.locator(".bar-row").first.click()
            assert 0 < rows.count() < total
            page.click("#reset")
            assert rows.count() == total
        else:
            assert page.locator(".charts").count() == 0
        rows.first.click()
        assert page.locator(".detail").count() == 1
        page.get_by_role("button", name="فارسی").click()
        assert page.locator("html").get_attribute("dir") == "rtl"
        assert page.locator("html").get_attribute("lang") == "fa"
        assert page.locator(".detail").count() == 1
        assert page.locator(".where bdi").first.evaluate("e => getComputedStyle(e).direction") == "ltr"
        for width in (360, 390, 768, 1440):
            page.set_viewport_size(dict(width=width, height=900))
            assert page.evaluate("document.documentElement.scrollWidth") <= width
        if page.locator(".bar-row").count():
            page.locator(".bar-row").first.click()
        filtered = rows.count()
        assert 0 < filtered <= total
        page.get_by_role("button", name="English").click()
        assert page.locator("html").get_attribute("dir") == "ltr"
        assert rows.count() == filtered
        with page.expect_download() as saved:
            page.locator(".export").click()
        import json
        assert len(json.loads(saved.value.path().read_text())["findings"]) == total
        page.emulate_media(media="print")
        assert not errors, errors
        page.close()
    browser.close()
