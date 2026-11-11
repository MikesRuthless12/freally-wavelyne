# Page override: Final check (TASK-437C)

Wins over `MASTER.md` where it speaks. Reference: `private/design/direction-c-hardware-modern.html`, the *Final check* panel.

Final check is its own window (about 1000 × 780), on a chassis. From top to bottom:

1. **The header:** the title *Final check* (20 px) at the start. At the end, *Hear it as* as an engraved label plus a **dropdown** (Flat · Phone · Car · Laptop · Small speaker · Earbuds; Flat first). It mirrors the Speakers tab's and is still click-free to switch.
2. **The tabs** in a recessed rail: **Masters · Speakers · Loudness Staircase · Spec Gate**, the chosen one a raised cap with a lit LED. At the rail's end an LED word: *Monitoring flat* (unlit), or *Monitoring as Phone* (lit).
3. **Masters:**
   - the engraved label *A master for each destination*;
   - the **multi-select dropdown** of destinations (All on top; the closed box shows *Spotify, CD + 2* and a count badge), with the link action *Where these numbers come from* beside it (it opens a short explanation in a well);
   - **a table in a well with only the ticked destinations**. Its columns: Destination · Target · Ceiling · File · Source (*The service's own figure* / *Wavelyne's default*) · Measured · Result. Each row's figures (LUFS, true peak, ceiling, rate, depth) are in tabular digits, and the result is an LED word (*Meets its row* / *Misses its row*);
   - *The car and phone checks* as a **display strip**: two cells, each an LED and a value (*Phone: holds up*).
4. **Speakers:** *Hear it as* (label plus dropdown) and its note *Monitoring only: what you hear here never reaches an export, a bounce or a master.*, then the voicings listed in a well.
5. **Loudness Staircase:** each section's short-term loudness as LED columns in a well, plus an LED word for the verdict (*The staircase climbs*). The chart has a text alternative.
6. **Spec Gate:** the rules table in a well (Rule · Limit · the master · Result).
7. **The foot:** at the start an LED word for the export state (*Not exported yet* / *Exported 3 masters*); at the end **the main key, EXPORT THE MASTERS (n)**. Its count follows the ticks, and it is disabled with nothing ticked, a line under it saying why.

Each destination's row and each figure the window shows today stays. Nothing loses its accessible name.
