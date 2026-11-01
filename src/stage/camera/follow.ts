/**
 * A point that follows another smoothly (the hand shots, TASK-380): critically damped, so it
 * never overshoots and never jolts — a hand's quick moves are glided over, its new place
 * reached in about `smoothMs`. At Reduce motion nothing glides: the point jumps to the hand
 * once the hand has gone `step` from it, and holds still in between.
 */

import * as THREE from 'three';

/** The longest frame stepped at once: after a pause, the follower does not leap. */
const MAX_STEP_MS = 100;
/** Closer than this (metres, metres a second), it has arrived. */
const SETTLED = 1e-4;

export class Follower {
  /** Where the point is. */
  readonly value = new THREE.Vector3();
  private readonly velocity = new THREE.Vector3();
  private readonly change = new THREE.Vector3();
  private readonly temp = new THREE.Vector3();
  private placed = false;

  constructor(private readonly smoothMs = 250) {}

  /** Whether it has been placed (a first target is jumped to). */
  get ready(): boolean {
    return this.placed;
  }

  /** At `to` at once, still. */
  snap(to: THREE.Vector3): void {
    this.value.copy(to);
    this.velocity.set(0, 0, 0);
    this.placed = true;
  }

  /** Forget where it was: the next target is jumped to. */
  reset(): void {
    this.placed = false;
    this.velocity.set(0, 0, 0);
  }

  /**
   * Toward `target` over `ms` (a frame's length); at Reduce motion (`step` metres), a jump once
   * it is that far away. Whether it is still on its way.
   */
  follow(target: THREE.Vector3, ms: number, step?: number): boolean {
    if (!this.placed) {
      this.snap(target);
      return false;
    }
    if (step !== undefined) {
      if (this.value.distanceTo(target) > step) this.snap(target);
      return false;
    }
    // The critically damped spring's closed form (Game Programming Gems 4, 1.10).
    const dt = Math.min(Math.max(ms, 0), MAX_STEP_MS) / 1000;
    const omega = 2000 / this.smoothMs;
    const x = omega * dt;
    const decay = 1 / (1 + x + 0.48 * x * x + 0.235 * x * x * x);
    this.change.subVectors(this.value, target);
    this.temp.copy(this.velocity).addScaledVector(this.change, omega).multiplyScalar(dt);
    this.velocity.addScaledVector(this.temp, -omega).multiplyScalar(decay);
    this.value.copy(target).add(this.change.add(this.temp).multiplyScalar(decay));
    return this.value.distanceTo(target) > SETTLED || this.velocity.length() > SETTLED;
  }
}
