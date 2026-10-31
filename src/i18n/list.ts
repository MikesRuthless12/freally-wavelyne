/**
 * ⛔⛔ **A LIST OF NAMES, IN THE READER'S OWN LANGUAGE** — *the melody, the
 * chords and the bass*; *la mélodie, les accords et la basse*. M2's
 * `/simplify`, 2026-10-30: the drop's notice, an import's answer, the grade's
 * suggestions and the walkthrough each built their own `Intl.ListFormat`, one
 * per sentence.
 *
 * ⚠ **One formatter per language, kept**: building one reads the locale's
 * data, and a language change is the only thing that asks for another.
 */

const formats = new Map<string, Intl.ListFormat>();

/** `items` joined as one phrase — *a, b and c* — in `locale`'s words. */
export function listOf(items: readonly string[], locale: string): string {
  let format = formats.get(locale);
  if (format === undefined) {
    format = new Intl.ListFormat(locale, { style: 'long', type: 'conjunction' });
    formats.set(locale, format);
  }
  return format.format(items);
}
