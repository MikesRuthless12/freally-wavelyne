/**
 * ⛔ **Save a whole rack, and recall one** — TASK-084A.
 *
 * ▶ The format, the bounds checks and the version warning are gated in
 * `wavelyne_project::chain_preset`. What is gated here is what only the interface
 * can get wrong: **that a cancelled dialog is not treated as an answer**, and
 * that what a recall could not promise is shown rather than swallowed.
 */

import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';

import { ChainPresetMenu } from './ChainPresetMenu';

describe('the chain preset menu', () => {
  it('offers nothing to save from an empty rack', () => {
    render(<ChainPresetMenu hasDevices={false} onSave={vi.fn()} onRecall={vi.fn()} />);
    expect(screen.getByTestId('chain-preset-save-open')).toBeDisabled();
    // ⚠ But recalling INTO an empty rack is the ordinary case — that is what a
    // producer starting from a shared chain does.
    expect(screen.getByTestId('chain-preset-recall')).toBeEnabled();
  });

  it('will not save a chain with no name', async () => {
    // ⚠ A file called "" is a file nobody can find again.
    const onSave = vi.fn().mockResolvedValue(true);
    render(<ChainPresetMenu hasDevices onSave={onSave} onRecall={vi.fn()} />);
    await userEvent.click(screen.getByTestId('chain-preset-save-open'));
    expect(screen.getByTestId('chain-preset-save')).toBeDisabled();
    await userEvent.type(screen.getByTestId('chain-preset-name'), '  ');
    expect(screen.getByTestId('chain-preset-save')).toBeDisabled();
    expect(onSave).not.toHaveBeenCalled();
  });

  it('saves under the name the producer typed', async () => {
    const onSave = vi.fn().mockResolvedValue(true);
    render(<ChainPresetMenu hasDevices onSave={onSave} onRecall={vi.fn()} />);
    await userEvent.click(screen.getByTestId('chain-preset-save-open'));
    await userEvent.type(screen.getByTestId('chain-preset-name'), '  Vocal chain  ');
    await userEvent.click(screen.getByTestId('chain-preset-save'));
    // ⚠ Trimmed: a producer's trailing space must not become part of a filename.
    expect(onSave).toHaveBeenCalledWith('Vocal chain');
  });

  it('shows what a recall could not promise', async () => {
    // ⛔⛔ **THE ONE THAT MATTERS.** A vendor is free to change what a plugin
    // state means between releases. Restoring one silently is worse than a
    // sentence a producer can remember reading when something sounds wrong.
    const said = 'Pro Compressor was saved with version 2.1.0 and this machine has 3.0.0';
    render(
      <ChainPresetMenu hasDevices onSave={vi.fn()} onRecall={vi.fn().mockResolvedValue([said])} />,
    );
    await userEvent.click(screen.getByTestId('chain-preset-recall'));
    expect(await screen.findByTestId('chain-preset-warnings')).toHaveTextContent(said);
  });

  it('says nothing when there is nothing to say', async () => {
    render(
      <ChainPresetMenu hasDevices onSave={vi.fn()} onRecall={vi.fn().mockResolvedValue([])} />,
    );
    await userEvent.click(screen.getByTestId('chain-preset-recall'));
    expect(screen.queryByTestId('chain-preset-warnings')).toBeNull();
  });

  it('leaves the last recall alone when the dialog is cancelled', async () => {
    // ⛔ **A cancelled dialog is not an answer.** Clearing the warnings on it
    // would wipe a sentence the producer may still be reading — and the moment
    // they are most likely to press *Recall* and change their mind is right
    // after reading one.
    const said = 'Pro Compressor was saved with version 2.1.0';
    const onRecall = vi.fn().mockResolvedValueOnce([said]).mockResolvedValueOnce(undefined);
    render(<ChainPresetMenu hasDevices onSave={vi.fn()} onRecall={onRecall} />);
    await userEvent.click(screen.getByTestId('chain-preset-recall'));
    await screen.findByTestId('chain-preset-warnings');
    await userEvent.click(screen.getByTestId('chain-preset-recall'));
    expect(screen.getByTestId('chain-preset-warnings')).toHaveTextContent(said);
  });
});
