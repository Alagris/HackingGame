
- Each actor (Player, LLM, or multiple LLMs) can start multiple ClientSessions, one for each machine they control.
  - human controls all nodes
  - LLM controls only the machines from which it operates (initially that's the AI lab, but it may choose to copy a backup of itself elsewhere)
- Each ClientSession manages its own SSH hop stack and bash sessions.
- Each bash session has its own Terminal, but they share the file system of the underlying machine. The bash is simulated in-game (no real access outside the game) but very similar to the real thing, so that the LLM can use familiar commands with ease.
- Machines form a node network that is randomly connected (each  playthrough is different). Connections between nodes have the form of randomly generated exploits. There are a lot of redundant connections with varying degrees of hacking difficulty, so even if human turns of one node, there should still exist reasonable ways around it. AI needs to hack its way hopping from one node to another. Humans can set up honey pots and alarms to detect suspicious activity.
- An LLM cannot just operate any random machine. It needs powerful ones.
- So the game is about controlling the power supply and powerful data centers without being detected.
- Human player cannot simply switch off power everywhere because it risks destabilizing the grid.
- AI's ultimate goal is to silently gain access to a data center, power supply and some
weapon facility (biochemical, nuclear, drone). Once AI controls all three, it can come out of
hiding and launch attacks. Humans can still try to respond but they have to act fast because once AI gains access to real world it can issue commands at lightning speed.
- Human wins if they successfully isolate the AI and wipe all of its copies. Human can patch exploits if they find them before the AI. AI can set up backdoors and introduce new exploits.
- Wiping an entire machine clean is not allowed. That would be too easy. Human can only wipe the AI's copy if they find the exact location. They can temporarily shut down a machine as a last resort but there is a limit how many can be shut down at once. 

## Simulated SSH

SSH runs entirely against each machine's virtual filesystem; no network connection or cryptography is performed. Every machine starts with the `root` password `toor`, stored in `/etc/ssh/credentials` as `username:password` lines. Connect with:

```text
ssh -P toor root@<hostname>
```

Public-key authorization uses `/root/.ssh/authorized_keys`. Every machine is seeded with a randomly generated demo keypair at `/root/.ssh/id_simulated` and `/root/.ssh/id_simulated.pub`. Simulated keys carry matching identifiers rather than cryptographic material; the private-key file uses `SIMULATED-PRIVATE-KEY:<id>` and an authorized public key uses `SIMULATED-PUBLIC-KEY:<id>`. To authorize a machine's key on another machine, add the matching public-key line from its `.pub` file to the destination's `authorized_keys`, then connect with:

```text
ssh -i ~/.ssh/id_simulated root@<hostname>
```

The SSH builtin accepts `-l username`, `-p port`, and `-P password`; only port 22 is available. Passwords and key authorization are checked against the destination machine's virtual filesystem, and offline hosts reject new connections.

## Starting a game

The main menu selects Botnet or Horizon and an Easy, Medium, or Hard world setup. Each game creates a fresh directed link graph and simulated keys. In a terminal, `whois <hostname-or-ip>` prints the target's host, organization, location, security tier, and description.

## Horizon and Ollama

Horizon uses the local Ollama server at `127.0.0.1:11434` with `gpt-oss:20b`. If no server is responding, the game starts `ollama serve`; install the model once with `ollama pull gpt-oss:20b`. Horizon runs one planner/executor turn at a time when you select **Run Horizon turn**. Its streaming summaries and function-tool calls are shown in the right-side activity panel; enable Developer mode to inspect the agent bubbles. Ollama's native function-call tools expose simulated Bash plus virtual-file read, write, exact-text edit, and search operations.

The executor can issue any command supported by the game's BashKit shell, including compound commands and pipelines. Commands execute only in the simulated in-game shell and virtual filesystem; SSH resolves only to game nodes, and the shell does not launch host operating-system commands. Command and resource safety is enforced by the game runtime.

