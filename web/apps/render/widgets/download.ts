// Hand the viewer a text file to save. Shared by the lab's TOML export (editor/io.ts) and
// params.json (settings/files.ts).
export function download(text: string, filename: string, type: string): void {
  const url = URL.createObjectURL(new Blob([text], { type }));
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  URL.revokeObjectURL(url);
}

/** A hidden file input that hands the chosen file's text (and name) to `take`. Click it to choose. */
export function filePicker(accept: string, take: (text: string, name: string) => void): HTMLInputElement {
  const file = document.createElement("input");
  file.type = "file";
  file.accept = accept;
  file.hidden = true;
  file.addEventListener("change", async () => {
    const chosen = file.files?.[0];
    file.value = "";
    if (chosen) take(await chosen.text(), chosen.name);
  });
  return file;
}
