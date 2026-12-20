from pathlib import Path
from playwright.sync_api import sync_playwright

with sync_playwright() as playwright:
    browser = playwright.chromium.launch(channel="chrome")
    page = browser.new_page()
    errors = []
    page.on("pageerror", lambda exc: errors.append(str(exc)))
    page.goto(Path("Astra-Manual-PT-BR.html").resolve().as_uri())
    assert page.locator("article").count() == 11
    missing = page.evaluate("""() => [...document.links].filter(a =>
        a.getAttribute('href').startsWith('#') &&
        !document.getElementById(decodeURIComponent(a.hash.slice(1)))).map(a => a.hash)""")
    assert not missing, missing
    for width in (390, 1280):
        page.set_viewport_size(dict(width=width, height=790))
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), width
        page.fill("#q", "ui.table")
        assert page.locator("article:visible").count() == 1
        page.fill("#q", "")
        page.click('nav a[href="#PROJETOS_UI"]')
        page.wait_for_function("document.querySelector('#PROJETOS_UI').getBoundingClientRect().y < 60")
        assert page.locator("#PROJETOS_UI pre").count() >= 4
        page.locator("#PROJETOS_UI button").first.click()
        print("PASS layout, chapter links, code and search", width)
    assert not errors, errors
    browser.close()
