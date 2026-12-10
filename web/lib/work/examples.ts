// The "From a file" pane's text: the snippet it shows and the hand-written example
// it offers. The other example, a week of screens, is generated when asked for (the engine's
// own `week_file`), so it is always a file this version runs.

/** The shape of a file, as the approved sheet shows it: two steps, the second on one plate. */
export const EXP_SNIPPET = [
  '{ "experiments": [',
  '  { "submit_time": 0,',
  '    "samples": 2,',
  '    "steps": [',
  '      { "kind": "liquid",',
  '        "samples": [0, 1],',
  '        "deps": [] },',
  '      { "kind": "incubate",',
  '        "samples": [0],',
  '        "deps": [0] }',
  "    ] }",
  "] }",
].join("\n");

/** One branching experiment: four plates prepared together (Multi/Short), each incubated on
 * its own for an hour (Single/Long), then read together (Multi/Long). */
export const DOSE_RESPONSE = `{"experiments": [
{"submit_time": 0, "samples": 4, "priority": 1, "steps": [
  {"kind": "liquid", "samples": [0, 1, 2, 3], "deps": []},
  {"kind": "incubate", "samples": [0], "deps": [0], "duration": 60},
  {"kind": "incubate", "samples": [1], "deps": [0], "duration": 60},
  {"kind": "incubate", "samples": [2], "deps": [0], "duration": 60},
  {"kind": "incubate", "samples": [3], "deps": [0], "duration": 60},
  {"kind": "liquidslow", "samples": [0, 1, 2, 3], "deps": [1, 2, 3, 4]}
]}
]}
`;

/** The generated example: the Screens preset, a week of it the default lab can run. */
export const SCREENS_WEEK = { name: "screens-week.json", experiments: 300 } as const;
