/**
 * ⛔ **THE TWO UNTRUSTED STRINGS IN AN UPDATE OFFER, MADE READABLE.**
 *
 * ▶ These lived inside `UpdatesSection.tsx` until the launch-time
 * `UpdatePrompt` needed the same two answers. ⚠ Copying them would have been
 * two renderings of one offer that could disagree about what a date is — and
 * the whole reason `readableDate` exists is that one of those renderings was
 * already wrong.
 */

/**
 * A date as something a person reads, or `null` if the string is not one.
 *
 * ⛔⛔ **`new Date('yesterday').toLocaleDateString()` is the literal text
 * "Invalid Date", and it reaches the screen.** Two strings arrive here that
 * nothing validates: `pub_date` out of `latest.json`, which `declared_date`
 * passes through exactly as the manifest spelled it, and `updateLastChecked`
 * out of `preferences.json`, which `parsePreferences` accepts as any non-empty
 * string. A release published with a typo in one field would print
 * "Invalid Date" under the version number on every producer's machine.
 *
 * ⚠ `null` rather than a placeholder, so each caller decides: the last-checked
 * readout falls back to "Never" — an unreadable stamp is not a record of a
 * check — and the offer simply drops the line.
 */
export function readableDate(value: string | null, how: 'date' | 'dateTime'): string | null {
  if (value === null || value === '') return null;
  const when = new Date(value);
  if (Number.isNaN(when.getTime())) return null;
  return how === 'date' ? when.toLocaleDateString() : when.toLocaleString();
}

/**
 * Bytes as something a person reads.
 *
 * ⚠ **Powers of 1024, labelled MB**, which is what every installer and every
 * operating system's file listing says. Being pedantically correct with "MiB"
 * here would make Wavelyne the only thing on the machine that disagrees with
 * the number beside the download.
 */
export function readableBytes(bytes: number): string {
  const mb = bytes / (1024 * 1024);
  return mb >= 10 ? `${Math.round(mb)} MB` : `${mb.toFixed(1)} MB`;
}
