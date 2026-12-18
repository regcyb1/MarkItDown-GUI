# /// script
# requires-python = ">=3.10"
# dependencies = ["python-docx", "python-pptx", "openpyxl", "xlwt", "reportlab", "pillow"]
# ///
"""Regenerate synthetic fixtures. Run: uv run scripts/make_fixtures.py
All content is invented. Never put real people or records here."""
import json
from pathlib import Path

from docx import Document
from openpyxl import Workbook
from pptx import Presentation
from pptx.util import Inches
from reportlab.lib.pagesizes import A4
from reportlab.pdfgen import canvas
import xlwt

OUT = Path(__file__).resolve().parent.parent / "fixtures"


def docx():
    d = Document()
    d.add_heading("Garden Club Handbook", level=1)
    d.add_paragraph("Welcome to the fictional Garden Club. This text is synthetic.")
    d.add_heading("Weekly Tasks", level=2)
    for t in ["Water the tomatoes", "Turn the compost", "Label new seedlings"]:
        d.add_paragraph(t, style="List Bullet")
    d.add_heading("Plot Sizes", level=2)
    tbl = d.add_table(rows=3, cols=2)
    for r, (a, b) in enumerate([("Plot", "Square metres"), ("North", "12"), ("South", "9")]):
        tbl.cell(r, 0).text, tbl.cell(r, 1).text = a, b
    d.save(OUT / "docx" / "sample.docx")


def pptx():
    p = Presentation()
    s = p.slides.add_slide(p.slide_layouts[1])
    s.shapes.title.text = "Solar System Basics"
    s.placeholders[1].text = "Eight planets\nOne star"
    s.notes_slide.notes_text_frame.text = "Speaker note: mention Pluto politely."
    s2 = p.slides.add_slide(p.slide_layouts[5])
    s2.shapes.title.text = "Planet Table"
    t = s2.shapes.add_table(3, 2, Inches(1), Inches(2), Inches(6), Inches(1.5)).table
    for r, (a, b) in enumerate([("Planet", "Moons"), ("Earth", "1"), ("Mars", "2")]):
        t.cell(r, 0).text, t.cell(r, 1).text = a, b
    p.save(OUT / "pptx" / "sample.pptx")


ROWS = [("Fruit", "Price", "Stock"), ("Apple", 1.2, 40), ("Banana", 0.5, 120), ("Cherry", 3.0, 15)]


def xlsx():
    wb = Workbook()
    ws = wb.active
    ws.title = "Inventory"
    for row in ROWS:
        ws.append(row)
    ws2 = wb.create_sheet("Schedule")
    ws2.append(["Week 1", None, "Week 2"])
    ws2.merge_cells("A1:B1")  # merged header cell
    ws2.append(["Mon", "Tue", "Mon"])
    ws2.append(["Dig", "Plant", "Water"])
    wb.save(OUT / "xlsx" / "sample.xlsx")


def xls():
    wb = xlwt.Workbook()
    ws = wb.add_sheet("Inventory")
    for r, row in enumerate(ROWS):
        for c, v in enumerate(row):
            ws.write(r, c, v)
    wb.save(str(OUT / "xls" / "sample.xls"))


def text_formats():
    (OUT / "csv" / "sample.csv").write_text("\n".join(",".join(map(str, r)) for r in ROWS) + "\n")
    (OUT / "json" / "sample.json").write_text(json.dumps({"club": "Chess", "members": ["Ada", "Alan"], "founded": 1999}, indent=2) + "\n")
    (OUT / "html" / "sample.html").write_text(
        "<!DOCTYPE html><html><head><title>Recipe</title></head><body>"
        "<h1>Pancakes</h1><p>A <a href=\"https://example.com\">simple</a> recipe.</p>"
        "<ul><li>Flour</li><li>Milk</li><li>Eggs</li></ul>"
        "<table><tr><th>Step</th><th>Minutes</th></tr><tr><td>Mix</td><td>5</td></tr></table>"
        "</body></html>\n")
    (OUT / "txt" / "sample.txt").write_text("Plain notes.\nSecond line.\n")


def pdf():
    c = canvas.Canvas(str(OUT / "pdf" / "sample.pdf"), pagesize=A4)
    c.setFont("Helvetica-Bold", 18)
    c.drawString(72, 770, "Bicycle Maintenance")
    c.setFont("Helvetica", 12)
    c.drawString(72, 740, "Check tyre pressure every week. This document is synthetic.")
    c.save()


def pdf_rich():
    from reportlab.lib.styles import getSampleStyleSheet
    from reportlab.platypus import (ListFlowable, ListItem, PageBreak, Paragraph,
                                    SimpleDocTemplate, Table)
    ss = getSampleStyleSheet()
    story = [
        Paragraph("Community Garden Report", ss["Title"]),
        Paragraph("Summary", ss["Heading1"]),
        Paragraph("This synthetic report describes a fictional garden. It has enough text that "
                  "line wrapping occurs naturally across the page width.", ss["Normal"]),
        Paragraph("Tasks", ss["Heading2"]),
        ListFlowable([ListItem(Paragraph(t, ss["Normal"])) for t in
                      ["Water beds", "Fix fence", "Order seeds"]], bulletType="bullet"),
        Paragraph("Budget", ss["Heading2"]),
        Table([["Item", "Cost"], ["Soil", "40"], ["Seeds", "15"]]),
        PageBreak(),
        Paragraph("Page Two", ss["Heading1"]),
        Paragraph("Second page text with numbers 12, 3.5 and symbols & < >.", ss["Normal"]),
    ]
    SimpleDocTemplate(str(OUT / "pdf" / "report.pdf"), pagesize=A4).build(story)


def images():
    from PIL import Image
    img = Image.new("RGB", (64, 48), (40, 120, 200))
    exif = Image.Exif()
    exif[0x010E] = "A blue test square"         # ImageDescription
    exif[0x013B] = "DocDrop Fixtures"           # Artist
    exif.get_ifd(0x8769)[0x9003] = "2024:05:06 07:08:09"  # DateTimeOriginal
    exif.get_ifd(0x8769)[0x9004] = "2024:05:06 07:08:09"  # CreateDate
    gps = exif.get_ifd(0x8825)                   # GPS: a made-up point
    gps[1], gps[2] = "N", (51.0, 30.0, 12.5)
    gps[3], gps[4] = "W", (0.0, 7.0, 39.0)
    img.save(OUT / "jpg" / "sample.jpg", exif=exif, quality=90)
    Image.new("RGBA", (32, 16), (0, 0, 0, 0)).save(OUT / "png" / "sample.png")


def scans():
    """Text rendered as pictures, for OCR tests."""
    from PIL import Image, ImageDraw, ImageFont
    from reportlab.pdfgen import canvas
    font = ImageFont.load_default(size=36)
    img = Image.new("RGB", (1000, 300), "white")
    d = ImageDraw.Draw(img)
    for y, line in [(40, "Scanned Notice"), (120, "The library opens at nine."),
                    (200, "Bring your own pencil.")]:
        d.text((40, y), line, fill="black", font=font)
    img.save(OUT / "png" / "scan.png")
    c = canvas.Canvas(str(OUT / "pdf" / "scanned.pdf"), pagesize=A4)  # image only
    c.drawImage(str(OUT / "png" / "scan.png"), 50, 500, width=500, height=150)
    c.save()
    c = canvas.Canvas(str(OUT / "pdf" / "scanned2.pdf"), pagesize=A4)  # two image-only pages
    for _ in range(2):
        c.drawImage(str(OUT / "png" / "scan.png"), 50, 500, width=500, height=150)
        c.showPage()
    c.save()
    c = canvas.Canvas(str(OUT / "pdf" / "scanned_pages.pdf"), pagesize=A4)  # 4 different pages
    from reportlab.lib.utils import ImageReader
    for word in ["Alpha page", "Bravo page", "Charlie page", "Delta page"]:
        page = Image.new("RGB", (1000, 150), "white")
        ImageDraw.Draw(page).text((40, 50), word, fill="black", font=font)
        c.drawImage(ImageReader(page), 50, 500, width=500, height=75)
        c.showPage()
    c.save()
    c = canvas.Canvas(str(OUT / "pdf" / "mixed.pdf"), pagesize=A4)    # text + image
    c.setFont("Helvetica", 14)
    c.drawString(72, 780, "Real text heading line")
    c.drawImage(str(OUT / "png" / "scan.png"), 50, 500, width=500, height=150)
    c.save()
    d = Document()
    d.add_heading("Poster Notes", level=1)
    d.add_paragraph("The poster below is a picture.")
    d.add_picture(str(OUT / "png" / "scan.png"))
    d.save(OUT / "docx" / "poster.docx")


def pdf_tables():
    """A ruled (grid) table in a PDF."""
    from reportlab.platypus import SimpleDocTemplate, Table, TableStyle, Paragraph
    from reportlab.lib.styles import getSampleStyleSheet
    from reportlab.lib import colors
    rows = [["Crop", "Rows", "Yield (kg)"], ["Beans", "3", "12.5"], ["Kale", "2", "8.0"],
            ["Tomato", "4", "20.1"], ["Onion", "5", "9.9"]]
    t = Table(rows)
    t.setStyle(TableStyle([("GRID", (0, 0), (-1, -1), 0.5, colors.black)]))
    SimpleDocTemplate(str(OUT / "pdf" / "tables.pdf"), pagesize=A4).build(
        [Paragraph("Harvest Table", getSampleStyleSheet()["Heading1"]), t])


def more_formats():
    """EPUB, ZIP, RSS, Atom, notebook, XML and code samples (all synthetic)."""
    import json as _json, zipfile
    for d in ["epub", "zip", "rss", "ipynb", "xml", "py"]:
        (OUT / d).mkdir(parents=True, exist_ok=True)
    chapters = [("ch1.xhtml", "Chapter One", "The garden opened in spring."),
                ("ch2.xhtml", "Chapter Two", "Volunteers planted beans and kale.")]
    with zipfile.ZipFile(OUT / "epub" / "sample.epub", "w") as z:
        z.writestr(zipfile.ZipInfo("mimetype"), "application/epub+zip")  # stored, first
        z.writestr("META-INF/container.xml", '<?xml version="1.0"?><container version="1.0" '
                   'xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles>'
                   '<rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>'
                   '</rootfiles></container>')
        items = "".join(f'<item id="c{i}" href="{n}" media-type="application/xhtml+xml"/>'
                        for i, (n, _, _) in enumerate(chapters))
        spine = "".join(f'<itemref idref="c{i}"/>' for i in range(len(chapters)))
        z.writestr("OEBPS/content.opf", '<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" '
                   'version="3.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/">'
                   '<dc:title>Garden Diary</dc:title><dc:creator>Sample Author</dc:creator></metadata>'
                   f'<manifest>{items}</manifest><spine>{spine}</spine></package>')
        for n, h, p in chapters:
            z.writestr(f"OEBPS/{n}", f'<?xml version="1.0"?><html xmlns="http://www.w3.org/1999/xhtml">'
                       f'<head><title>{h}</title></head><body><h1>{h}</h1><p>{p}</p></body></html>')
    with zipfile.ZipFile(OUT / "zip" / "sample.zip", "w", zipfile.ZIP_DEFLATED) as z:
        z.write(OUT / "csv" / "sample.csv", "data/sample.csv")
        z.write(OUT / "html" / "sample.html", "page.html")
        z.write(OUT / "docx" / "sample.docx", "docs/sample.docx")
    items = [("First harvest", "Mon, 06 May 2024 09:00:00 GMT", "https://example.com/1",
              "<p>We picked <b>radishes</b>.</p>"),
             ("Rain delay", "Tue, 07 May 2024 09:00:00 GMT", "https://example.com/2", "Too wet to dig.")]
    rss = "".join(f"<item><title>{t}</title><link>{l}</link><pubDate>{d}</pubDate>"
                  f"<description><![CDATA[{b}]]></description></item>" for t, d, l, b in items)
    (OUT / "rss" / "sample.rss").write_text('<?xml version="1.0"?><rss version="2.0"><channel>'
        '<title>Garden News</title><link>https://example.com</link>'
        f'<description>Updates from the plot.</description>{rss}</channel></rss>')
    atom = "".join(f'<entry><title>{t}</title><link href="{l}"/><updated>2024-05-0{i+6}T09:00:00Z</updated>'
                   f'<summary>{b if "<" not in b else "We picked radishes."}</summary></entry>'
                   for i, (t, d, l, b) in enumerate(items))
    (OUT / "rss" / "feed.atom").write_text('<?xml version="1.0" encoding="utf-8"?>'
        '<feed xmlns="http://www.w3.org/2005/Atom"><title>Garden Atom</title>'
        f'<updated>2024-05-07T09:00:00Z</updated>{atom}</feed>')
    nb = {"nbformat": 4, "nbformat_minor": 5, "metadata": {"kernelspec": {"name": "python3", "language": "python"}},
          "cells": [{"cell_type": "markdown", "metadata": {}, "source": ["# Plot yields\n", "Simple sums."]},
                    {"cell_type": "code", "metadata": {}, "execution_count": 1, "outputs": [],
                     "source": ["beans = [3, 4, 5]\n", "print(sum(beans))"]}]}
    (OUT / "ipynb" / "sample.ipynb").write_text(_json.dumps(nb, indent=1))
    (OUT / "xml" / "sample.xml").write_text('<?xml version="1.0"?><plots><plot id="1"><crop>Beans</crop>'
        '<rows>3</rows></plot><plot id="2"><crop>Kale</crop><rows>2</rows></plot></plots>')
    (OUT / "py" / "sample.py").write_text('def total(rows):\n    """Sum the rows."""\n    return sum(rows)\n\n\n'
        'print(total([3, 4, 5]))\n')


if __name__ == "__main__":
    for d in ["docx", "pptx", "xlsx", "xls", "csv", "json", "html", "txt", "pdf", "jpg", "png"]:
        (OUT / d).mkdir(parents=True, exist_ok=True)
    docx(); pptx(); xlsx(); xls(); text_formats(); pdf(); pdf_rich(); images(); scans(); more_formats(); pdf_tables()
    print("fixtures written to", OUT)
