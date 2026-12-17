// A lab file the page bundles as text (apps/render/editor/importsheet.ts imports the examples with
// `with { type: "text" }`): bun reads it as a string, and this tells the typecheck so.
declare module "*.toml" {
  const text: string;
  export default text;
}
