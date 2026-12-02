# arena-policy: the house pilot as a small trained network (policy1)

Findings, numbers and the reasoning: `docs/ngc1980/findings/native-arena-policy.md`. The Rust side (encoder, forward
pass, the entrant) is `native/crates/ngc-arena/src/policy.rs`; the tools are `--example policy`.

```text
# an environment of its own (processor-only PyTorch; nothing system-wide)
~/.local/bin/uv venv --python ~/.local/bin/python3.11 ~/.cache/ngc-policy1/venv
VIRTUAL_ENV=~/.cache/ngc-policy1/venv ~/.local/bin/uv pip install --index-url https://download.pytorch.org/whl/cpu torch numpy

cd native && cargo build --release -j 4 -p ngc-arena --example policy
P=./target/release/examples/policy
# 1. imitation data: the scripted pilot flies, disturbed (stick noise, gusts), at the rates and delays it will meet
# (the weights committed, m8: these two, then step 2)
nice -n 10 $P gen ~/.cache/ngc-policy1/data/d9.bin --flights 1000 --noise 0.12 --threads 14 --seed0 9
nice -n 10 $P gen ~/.cache/ngc-policy1/data/d10.bin --flights 500 --noise 0.12 --rates 10,5,4,3,2 --threads 14 --seed0 10
# 2. train (processor, ~1 min); --near weighs the last 15 m
nice -n 10 ~/.cache/ngc-policy1/venv/bin/python tools/arena-policy/train.py OUT.ngcpol d9.bin d10.bin --near 4
# 3. (tried, did not help: findings) DAgger: the learner flies a share, the teacher says what it would have done
nice -n 10 $P gen ~/.cache/ngc-policy1/data/dN.bin --flights 800 --learner OUT.ngcpol --beta 0.6 --seed0 N
# 4. (tried, did not help) the trial in the simulator: evolution strategies on the event's score
nice -n 10 $P es OUT.ngcpol OUT-es.ngcpol --gens 16 --pop 24 --eps 8 --sigma 0.004 --lr 0.0001 --limit 300
# 5. judge it
$P grid tools/arena-policy/weights/e0-pilot.ngcpol      # the responsiveness grid
$P held tools/arena-policy/weights/e0-pilot.ngcpol      # starts never trained on
$P time tools/arena-policy/weights/e0-pilot.ngcpol      # decision time, size
$P results tools/arena-policy/weights/e0-pilot.ngcpol DIR   # the ladder's records (entrant, results, replays)
$P client tools/arena-policy/weights/e0-pilot.ngcpol --port P --rate 30   # against `serve`
```

The weights file (`weights/*.ngcpol`): a text header (`NGCPOL 1`, the encoding's version, what it was trained on,
`dims`), the line `data`, then little-endian f32 (input mean, input spread, each layer's weights out x in and biases).
