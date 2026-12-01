# 🧩 Configuration

The configuration is intentionally small. All fields are optional — the instance name is derived from the `instances` map key. When using a config file, omitted fields are left unset; no defaults are injected. Defaults only apply in the interactive wizard flow.

The top-level config is an `instances` map, where each key is the instance name:

```yaml
instances:
  MyInstance:
    username: wsluser
```

## Core fields (per instance)

| Field                | Description                                                                 | Example / Reference                 |
| -------------------- | --------------------------------------------------------------------------- | ----------------------------------- |
| `override`           | Replace existing instance if it exists                                      | `true`                              |
| `depends_on`         | Instance names that must finish provisioning first                          | see [Ordering and dependencies](#ordering-and-dependencies) |
| `username`           | Default user                                                                | `wsluser`                           |
| `password`           | Optional password (hashed for cloud-init)                                   | `root`                              |
| `install_dir`        | Target install directory                                                    | `%userprofile%/VMs`                 |
| `cloud_init_timeout` | Cloud-init provisioning timeout in seconds (default: 900)                  | `2700`                              |
| `proxy`              | HTTP/HTTPS proxy settings                                                   | see [Proxy](#proxy)                 |
| `image`              | Image source (distro or file/URL)                                           | see [Image Sources](#image-sources) |
| `cloud_init`         | Cloud-init user-data (file or inline)                                       | see [Cloud Init](#cloud-init)       |
| `files`              | Files or directories to copy into the instance                              | see [Files](#files)                 |
| `scripts`            | Shell commands to run inside the instance after creation and file transfers | see [Scripts](#scripts)             |

Example `config.yaml` with a file-based cloud-init and an official distro:

```yaml
instances:
  UbuntuWslDev:
    override: true
    username: wsluser
    password: root

    proxy:
      http: http://proxy.local:8080
      https: http://proxy.local:8080
      no_proxy: localhost,127.0.0.1

    install_dir: "%userprofile%/VMs"

    cloud_init:
      type: file
      path: "cloud-init.yaml"

    image:
      type: distro
      name: Ubuntu
```

## Ordering and dependencies

Instances without dependencies are provisioned in YAML declaration order.
Earlier versions sorted instances alphabetically; configs that relied on that
behavior must now declare their intended order or dependencies explicitly.

Use `depends_on` to name prerequisites, even when they are declared later:

```yaml
instances:
  UbuntuDev:
    depends_on:
      - wsl-vpnkit
    image:
      type: distro
      name: Ubuntu

  wsl-vpnkit:
    username: root
    image:
      type: file
      path: "https://github.com/sakai135/wsl-vpnkit/releases/download/v0.4.5/wsl-vpnkit-amd64.wsl"
```

Here `wsl-vpnkit` is processed before `UbuntuDev`. Scheduling is sequential:
at each step, WSLForge selects the earliest declared instance whose dependencies
have finished. Each instance is processed once, even if several instances depend
on it. The results table follows the resolved provisioning order.

- A dependency finishes cloud-init, file transfers, and post-create scripts
  before a dependent starts. This is not an application-level health check.
- An existing instance skipped because `override: false` satisfies its
  dependents, but its internal setup is not revalidated or updated.
- If a dependency fails, its dependents are reported as failed with a blocking
  reason and are not provisioned. This propagates to transitive dependents;
  unrelated instances can still proceed.
- Unknown names, self-dependencies, and dependency cycles are rejected by
  `--validate` and before provisioning prepares or updates WSL.
- `--dry-run` prints the resolved order and each instance's dependencies without
  creating instances. A dependency planned for creation does not block its
  dependents in the dry-run plan.

## Proxy

Configure HTTP/HTTPS proxy settings for the instance. All fields are optional.

```yaml
proxy:
  http: http://proxy.local:8080
  https: http://proxy.local:8080
  no_proxy: localhost,127.0.0.1
```

## Cloud init

Use cloud-init to bootstrap packages and settings on first boot. Wslforge waits for provisioning to complete before running file transfers and scripts — ensuring the instance is fully ready before any post-create steps run. You can reference a file or embed the YAML inline.

When cloud-init is configured, wslforge polls `cloud-init status` every 2 seconds until it reaches a terminal state. The default timeout is **900 seconds**. Set `cloud_init_timeout` on an instance to change it for that instance, or pass `--cloud-init-timeout <seconds>` to override it for all instances in that run. The final status is printed after the spinner clears.

```yaml
instances:
  MyInstance:
    cloud_init_timeout: 2700  # 45 minutes
```

| Status reported       | Behaviour                                              |
| --------------------- | ------------------------------------------------------ |
| `status: done`        | ✅ Success — provisioning continues                    |
| `status: error`       | ❌ Fails — provisioning stops with an error            |
| `status: disabled`    | ⚠️ Warning — cloud-init was disabled, continues       |
| `status: not run`     | ⚠️ Warning — cloud-init did not run, continues        |
| cloud-init not found  | ⚠️ Warning — cloud-init is not installed, continues   |
| timeout exceeded      | ❌ Fails — provisioning stops with a timeout error     |

Both `file` and `inline` content are rendered as **Jinja templates** before being written as user-data. Instance fields are available as direct template variables (e.g. `{{ name }}`, `{{ username }}`), and the hashed password is available as `{{ password_hash }}`. Proxy fields are available as `{{ proxy.http }}`, `{{ proxy.https }}`, `{{ proxy.no_proxy }}`. Custom variables defined under `vars:` are accessible as `{{ vars.my_key }}` and support strings, arrays, and nested objects:

```yaml
vars:
  timezone: Europe/Paris # string  → {{ vars.timezone }}
  packages: # array   → {% for p in vars.packages %}
    - curl
    - git
  motd: # object  → {{ vars.motd.title }}
    title: "Welcome"
    message: "Provisioned by wslforge"
```

Cloud-init types:

| Type     | Description                | Example                   |
| -------- | -------------------------- | ------------------------- |
| `file`   | Load user-data from a file | `path: "cloud-init.yaml"` |
| `inline` | Inline YAML user-data      | `content: \| ...`         |

File-based user-data (recommended for larger configs):

```yaml
cloud_init:
  type: file
  path: "cloud-init.yaml"
```

Inline user-data (handy for small, self-contained configs):

```yaml
cloud_init:
  type: inline
  content: |
    #cloud-config
    packages:
      - curl
```

## Image Sources

Pick where the root filesystem comes from: an official WSL distro or a rootfs archive.

| Type     | Description                              | Example                               |
| -------- | ---------------------------------------- | ------------------------------------- |
| `distro` | Install from official WSL distro         | `name: Ubuntu`                        |
| `file`   | Import from a local path or a remote URL | `path: "%USERPROFILE%/Downloads/..."` |

Official WSL distro (simple and quick):

```yaml
image:
  type: distro
  name: Ubuntu
```

Local rootfs archive:

```yaml
image:
  type: file
  path: "%USERPROFILE%/Downloads/ubuntu-noble-wsl-amd64-ubuntu.rootfs.tar.gz"
```

Remote URL (downloaded automatically before import):

```yaml
image:
  type: file
  path: "https://github.com/sakai135/wsl-vpnkit/releases/latest/download/wsl-vpnkit.tar.gz"
```

## Files

Copy files or directories into the instance after creation. Useful for injecting certificates, config files, or scripts. If `src` points to a directory, the entire directory is transferred recursively.

```yaml
files:
  - src: "motd.txt"
    dest: /etc/motd
    mode: "644"
  - src: "%USERPROFILE%/certs/company.crt"
    dest: /usr/local/share/ca-certificates/company.crt
    owner: root
    mode: "644"
  - src: "%USERPROFILE%/dotfiles/config"
    dest: /home/user/.config
    owner: user
    mode: "755"
```

| Field   | Description                                         | Required |
| ------- | --------------------------------------------------- | -------- |
| `src`   | Local source path — file or directory (env vars OK) | yes      |
| `dest`  | Destination path inside the WSL instance            | yes      |
| `owner` | File/directory owner (e.g. `root`)                  | no       |
| `mode`  | File/directory permissions (e.g. `"644"`, `"755"`)  | no       |

**Path expansion in `dest`:**

- `~` is expanded to the instance user's home directory (e.g. `/home/user`)
- If `dest` ends with `/`, the source filename is appended — e.g. `dest: /etc/ssl/certs/` with `src: company.crt` writes to `/etc/ssl/certs/company.crt`

## Scripts

Run commands inside the instance after creation. Runs after file transfers.

```yaml
scripts:
  run:
    - "systemctl enable my-service"
    - "systemctl start my-service"
```

| Field   | Description                                    | Default |
| ------- | ---------------------------------------------- | ------- |
| `run`   | List of commands to execute                    | —       |
| `shell` | Shell used to run commands (e.g. `bash`, `sh`) | `sh`    |

Each entry is passed to `<shell> -c` inside the instance. The default shell is `sh`, which works on any distro including Alpine-based images. Override to `bash` if your scripts require it:

```yaml
scripts:
  shell: bash
  run:
    - "source /etc/profile && my-bash-script"
```

**Path expansion in scripts:**

- `~/` is expanded to the instance user's home directory — the same expansion applied to `dest` in file transfers. For example, `bash ~/setup.sh` becomes `bash /home/wsluser/setup.sh` when `username: wsluser`.
