export function downloadCsv(csv: string, filename: string) {
  const url = URL.createObjectURL(new Blob([csv], { type: "text/csv;charset=utf-8" }));
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = filename;
  anchor.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export function encodeCsvRow(values: string[]) {
  return values.map((value) => {
    // Spreadsheet programs can interpret user-entered names and IDs as formulas.
    const escaped = /^[=+@-]/.test(value.trimStart()) || /^[\t\r\n]/.test(value) ? "'" + value : value;
    return '"' + escaped.replace(/"/g, '""') + '"';
  }).join(",");
}
