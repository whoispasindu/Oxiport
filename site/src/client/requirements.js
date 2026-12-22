const NAME = /^["']?([A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?)\s*(?:\[[^\]]*\])?\s*(?:$|[=<>!~;@,"'\\])/;

/** Package names compare without case and with one kind of separator, as pip does. */
export const normalize = (name) => name.toLowerCase().replace(/[-_.]+/g, "-");

/** The package names in a requirements file, or null when the text is only a search word. */
export const parseRequirements = (text) => {
  const lines = text
    .split("\n")
    .map((line) => line.replace(/(^|\s)#.*/, "").trim())
    .filter(Boolean);
  if (lines.length === 1 && /^[\w.\- ]*$/.test(lines[0])) return null;
  const names = lines.map((line) => line.match(NAME)?.[1]).filter(Boolean);
  return [...new Set(names.map(normalize))];
};
