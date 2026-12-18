# Three native DKs

Use the local codex/native-dk branches of Clone Maker and the Project Rio fork.
Use the USA retail disc. Keep all generated model files private.

## Build the models

Run this command from tools/clonemaker/core. Use a new output directory.

    cargo run --locked --example native_dk -- /path/to/retail.iso /path/to/models

The example checks the near model against the ARAM body. It fits each jersey to both
model sizes. It checks the length and the five header offsets. It leaves the disc unchanged.

## Run the offline test

Set RIO_NATIVE_DK to the absolute models directory for the test process only.
Use a separate Rio profile. Start with a Fast Reset HUD. Set player one to away.
Assign native character ID 2 to the first three away roster entries.
Use a different captain. Set unique fielding positions for all nine players.

| Team | Roster | Jersey | Trim | First test position |
| --- | --- | --- | --- | --- |
| 0 | 0 | 07 | Purple | Third base |
| 0 | 1 | 42 | Red | Shortstop |
| 0 | 2 | 99 | Green | Pitcher |

Save the raw HUD before the next game. Keep the raw game report and the NativeDK trace.
Check the jersey numbers during each swing. Check the roster number and character ID in each event.
Check pitching credit after the change of sides. Confirm three distinct field model buffers.

## Replay the captured evidence

Run the following command from tools/clonemaker.

    python3 emu/verify_native_dk.py /path/to/Evidence

Use the two saved Mac runs for this check. The verifier expects their specific outcomes.
Each run has a starting HUD, live HUD, game report and model trace.
The partial run stopped in the bottom of the first. The final run started with a 2–0 home lead
in the third and closed normally. The game credited the single to roster 2.

## Limits

Use the experiment offline. The mapping is fixed to the three team 0 slots.
Do not import the files as a v1 matchup. The draft, NetPlay and league adapters need separate tests.
