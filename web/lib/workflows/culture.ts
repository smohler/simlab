// Cell culture, as experiments: one flask or plate is a plate, and one visit to the instruments
// (a passage, a feed) is an experiment. The days a culture grows between visits it spends in
// storage, which in an automated culture system IS the incubator hotel; an experiment's own
// Incubator step is only the minutes at 37 °C inside the visit. Minutes are from the Gibco and
// ATCC subculture protocols, Thermo's Countess, Celigo imaging and the GiWi cardiomyocyte
// protocol (sources in the PR that added this file); liquid-handler minutes per vessel are
// estimates, no source states one.
//
// Classes say how an instrument takes vessels: a liquid handler works a deck of several through a
// protocol (Multi/Long); a centrifuge spins several briefly (Multi/Short); an incubator, a cell
// counter and an imager take one at a time (Single/Long, the imager as the reading).
import { step, type ListExperiment } from "../work/explist.js";

const image = (minutes: number): ListExperiment["read"] => ({ name: "Image", type: "Imager", minutes });

/** An adherent line (HEK293, HeLa) split: wash, TrypLE at 37 °C, spin, count, reseed. */
export const ADHERENT: ListExperiment = { name: "Adherent passage", count: 200, plates: 1, dueHours: 2, read: image(5),
  stages: [[step("Wash, add TrypLE", "Liquid handler", "ml", 5)], [step("Dissociate", "Incubator", "sl", 10)],
    [step("Neutralize", "Liquid handler", "ml", 5)], [step("Spin", "Centrifuge", "ms", 5)],
    [step("Count", "Cell counter", "sl", 1)], [step("Reseed", "Liquid handler", "ml", 5)]] };

/** A suspension line (Jurkat, CHO-S) split back: count and dilute, nothing to detach. */
export const SUSPENSION: ListExperiment = { name: "Suspension passage", count: 300, plates: 1, dueHours: 1,
  read: { name: "Check density", type: "Cell counter", minutes: 1 },
  stages: [[step("Count", "Cell counter", "sl", 1)], [step("Dilute to density", "Liquid handler", "ml", 5)]] };

/** A feed of an iPSC-to-cardiomyocyte differentiation (GiWi): fresh medium, then a look at the wells. */
export const FEED: ListExperiment = { name: "Differentiation feed", count: 400, plates: 1, dueHours: 1, read: image(10),
  stages: [[step("Change medium", "Liquid handler", "ml", 10)]] };
