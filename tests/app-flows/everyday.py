# Two tables as everyday programs write them come out of another program together, three presses turn them into TSV, and
# Python's csv finds every cell again. tests/app-run/run.py plays this and says what each word means. Whoever changes a
# line here or takes one out gives the reason beside it, or check-test-suppression turns red.

sales = table("Umsätze 2026.csv", ";", [
    ["Kunde", "Ort", "Summe"],
    ["Müller", "Köln", "12.50"],
    ["Groß; Söhne", "Münster", "7.00"],
    ["Yılmaz", "Öhringen", "100.25"],
])
customers = table("Kunden.csv", ";", [
    ["Name", "Straße", "Nummer"],
    ["Anna Weiß", "Am Brühl", "12"],
    ["José Peña", "Hauptstraße; Hof", "3"],
])

start()
sees("Drop files here, or click to choose files")

drag(sales, customers, onto="Drop files here, or click to choose files")
hears("copy")
sees("2 CSV files")

press("Continue")
sees("Convert to")

press("Convert")
sees("Results")
cells("Umsätze 2026.tsv", "\t", sales)
cells("Kunden.tsv", "\t", customers)
holds(sales, customers, "Umsätze 2026.tsv", "Kunden.tsv")
sees(folder)

press("Open folder")
opened(folder)
