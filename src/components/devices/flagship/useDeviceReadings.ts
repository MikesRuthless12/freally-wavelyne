/**
 * ⛔ **A shown device's own readings, read while its face is** (TASK-654): the one copy,
 * `../faceReadings` (`useShownReadings` holds the device shown and reads; `readingAt` reads one).
 * ⚠ Kept as this family's names for them, so its faces read as they did.
 */

export {
  READINGS_POLL_MS as READ_EVERY_MS,
  readingAt,
  useShownReadings as useDeviceReadings,
} from '../faceReadings';
