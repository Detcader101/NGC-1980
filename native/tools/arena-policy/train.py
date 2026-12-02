"""Train the house pilot's network by imitation (policy1; docs/ngc1980/findings/native-arena-policy.md).

Reads the rows written by `cargo run --release -p ngc-arena --example policy -- gen OUT.bin ...` (little-endian f32:
the encoder's N_OBS inputs, the teacher's N_ACT answers, the flight's number, its frame rate), trains a plain
multi-layer perceptron (tanh hidden layers, a linear output) on the processor, and writes the weights in the format
`ngc_arena::policy::Mlp::from_bytes` reads.

    python train.py OUT.ngcpol DATA.bin [DATA2.bin ...] [--hidden 128,128] [--epochs 30] [--note "..."]

The network's last output is the `sas_on` press (a logit, binary cross-entropy); the others are the axes and the head
(mean squared error, weighted per output: the collective most, it lands her).
"""

import argparse
import os
import time

import numpy as np
import torch
from torch import nn

N_OBS, N_ACT = 140, 7
# the encoder's "distance to the destination / 10 m" (e0-obs/3 and /4, frame feature 36)
NEAR_COL = 36
ROW = N_OBS + N_ACT + 2
ENCODING = "e0-obs/4"
# per-output weights of the squared error: cyclic x, y, collective, pedal, head yaw, head pitch
W_OUT = [2.0, 2.0, 8.0, 1.0, 0.5, 0.5]


def load(paths):
    parts = []
    for i, p in enumerate(paths):
        a = np.fromfile(p, dtype="<f4").reshape(-1, ROW).copy()
        a[:, -2] += i * 1_000_000  # flight ids unique across files
        parts.append(a)
    return np.concatenate(parts)


def mlp(dims):
    layers = []
    for i in range(len(dims) - 1):
        layers.append(nn.Linear(dims[i], dims[i + 1]))
        if i + 2 < len(dims):
            layers.append(nn.Tanh())
    return nn.Sequential(*layers)


def export(path, net, mean, std, dims, header):
    with open(path, "wb") as f:
        lines = ["NGCPOL 1", f"encoding {ENCODING}", "act tanh"] + header + ["dims " + " ".join(map(str, dims)), "data"]
        f.write(("\n".join(lines) + "\n").encode())
        f.write(mean.astype("<f4").tobytes())
        f.write(std.astype("<f4").tobytes())
        for m in net:
            if isinstance(m, nn.Linear):
                f.write(m.weight.detach().numpy().astype("<f4").tobytes())  # out x in, row-major
                f.write(m.bias.detach().numpy().astype("<f4").tobytes())


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("data", nargs="+")
    ap.add_argument("--hidden", default="128,128")
    ap.add_argument("--epochs", type=int, default=30)
    ap.add_argument("--batch", type=int, default=4096)
    ap.add_argument("--lr", type=float, default=2e-3)
    ap.add_argument("--threads", type=int, default=8)
    ap.add_argument("--note", default="")
    ap.add_argument("--init", default="", help="a .pt state to start from")
    ap.add_argument("--near", type=float, default=0.0, help="extra weight of rows within 15 m of the destination")
    a = ap.parse_args()
    torch.set_num_threads(a.threads)
    torch.manual_seed(0)
    d = load(a.data)
    flights = np.unique(d[:, -2])
    rng = np.random.default_rng(0)
    val_f = set(rng.choice(flights, size=max(1, len(flights) // 10), replace=False).tolist())
    is_val = np.array([x in val_f for x in d[:, -2]])
    x = d[:, :N_OBS]
    y = d[:, N_OBS : N_OBS + N_ACT]
    mean = x[~is_val].mean(0)
    std = np.maximum(x[~is_val].std(0), 1e-3)
    xt = torch.tensor((x - mean) / std, dtype=torch.float32)
    yt = torch.tensor(y, dtype=torch.float32)
    tr = torch.tensor(np.nonzero(~is_val)[0])
    va = torch.tensor(np.nonzero(is_val)[0])
    hidden = [int(h) for h in a.hidden.split(",") if h]
    dims = [N_OBS] + hidden + [N_ACT]
    net = mlp(dims)
    if a.init:
        net.load_state_dict(torch.load(a.init))
    nw = sum(p.numel() for p in net.parameters())
    print(f"{len(d)} rows ({len(tr)} train, {len(va)} validation, {len(flights)} flights); dims {dims}; {nw} weights")
    wo = torch.tensor(W_OUT)
    opt = torch.optim.Adam(net.parameters(), lr=a.lr)
    steps = a.epochs * ((len(tr) + a.batch - 1) // a.batch)
    sched = torch.optim.lr_scheduler.OneCycleLR(opt, max_lr=a.lr, total_steps=steps)
    bce = nn.BCEWithLogitsLoss()

    # the last metres weigh more (the let-down over the pad is a few percent of the rows and decides the landing)
    near = torch.tensor(1.0 + a.near * (x[:, NEAR_COL] < 1.5), dtype=torch.float32)

    def loss_of(idx):
        o = net(xt[idx])
        t = yt[idx]
        w = near[idx][:, None]
        se = ((o[:, :6] - t[:, :6]) ** 2 * wo * w).sum(0) / w.sum()
        return se.sum() + 0.1 * bce(o[:, 6], t[:, 6]), se

    t0 = time.time()
    for ep in range(a.epochs):
        perm = tr[torch.randperm(len(tr))]
        net.train()
        for i in range(0, len(perm), a.batch):
            l, _ = loss_of(perm[i : i + a.batch])
            opt.zero_grad()
            l.backward()
            opt.step()
            sched.step()
        net.eval()
        with torch.no_grad():
            lt, _ = loss_of(tr[: 200_000])
            lv, se = loss_of(va)
            rmse = (se / wo).sqrt().numpy()
        print(
            f"epoch {ep + 1:3d} train {lt.item():.5f} validation {lv.item():.5f} rmse "
            + " ".join(f"{v:.4f}" for v in rmse)
            + f" ({time.time() - t0:.0f} s)",
            flush=True,
        )
    torch.save(net.state_dict(), a.out + ".pt")
    header = [
        "kind trained-policy (imitation of the scripted pilot, pilot.rs)",
        "data " + " ".join(os.path.basename(p) for p in a.data) + f" ({len(d)} rows, {len(flights)} flights)",
        f"validation {lv.item():.5f} rmse " + " ".join(f"{v:.4f}" for v in rmse),
    ]
    if a.note:
        header.append("note " + a.note)
    export(a.out, net, mean, std, dims, header)
    print("wrote", a.out, os.path.getsize(a.out), "bytes")


if __name__ == "__main__":
    main()
