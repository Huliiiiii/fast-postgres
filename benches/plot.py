# /// script
# requires-python = "==3.15.*"
# dependencies = ["matplotlib==3.11.2", "numpy==2.5.5"]
# ///

"""Plot query latency and client CPU time and refresh their Markdown tables."""

import argparse
import csv
import json
import re
from dataclasses import dataclass
from math import ceil
from pathlib import Path
from statistics import mean, median

import matplotlib
import numpy as np

matplotlib.use("Agg")
from matplotlib import pyplot as plt
from matplotlib.lines import Line2D
from matplotlib.patches import Patch
from matplotlib.ticker import FuncFormatter, LogLocator, NullFormatter

BENCHES = Path(__file__).resolve().parent
RESULTS = BENCHES / "results"
PLOTS = BENCHES / "plots"
REPORTS = {
    ("queries", "tcp"): BENCHES / "README.md",
    ("queries", "unix"): BENCHES / "unix-socket.md",
    ("sync", "tcp"): BENCHES / "sync.md",
    ("sync", "unix"): BENCHES / "sync.md",
}
RUNTIME_LABELS = {"queries": "Tokio", "sync": "Sync"}
MODE_LABELS = {"stream": "Stream", "collect": "Collect"}
DRIVER_LABELS = {
    "fast-postgres": "fast-postgres",
    "zero-postgres": "zero-postgres",
    "xitca-postgres": "xitca-postgres",
    "tokio-postgres": "tokio-postgres",
    "diesel-async": "diesel-async",
    "sqlx": "SQLx (Tokio)",
    "fast-postgres-blocking": "fast-postgres",
    "zero-postgres-sync": "zero-postgres",
    "xitca-postgres-sync": "xitca-postgres",
    "postgres": "postgres",
    "diesel": "diesel",
    "libpq": "libpq",
}
DRIVER_COLORS = {
    "fast-postgres": "#006bc4",
    "zero-postgres": "#087d64",
    "xitca-postgres": "#6a42a5",
    "tokio-postgres": "#a94608",
    "diesel-async": "#4c5a6d",
    "sqlx": "#a62f54",
    "fast-postgres-blocking": "#006bc4",
    "zero-postgres-sync": "#087d64",
    "xitca-postgres-sync": "#6a42a5",
    "postgres": "#a94608",
    "diesel": "#4c5a6d",
    "libpq": "#826400",
}
TRANSPORT_NAMES = {"tcp": "TCP", "unix": "Unix socket"}
FIGURE_LINK = r"^!\[(?P<alt>[^\n]*)\]\((?P<chart>[^\n()]+\.png)\)"
MIN_ROUNDS = 6


def readme_titles(readme):
    titles = {}
    headings_and_figures = rf"^### (?P<title>.+)$|{FIGURE_LINK}"
    for match in re.finditer(headings_and_figures, readme, re.MULTILINE):
        if match["title"]:
            title = match["title"]
            continue

        chart = Path(match["chart"])
        if chart.parent != Path("plots"):
            continue
        workload, _, _ = chart.stem.rsplit("-", 2)
        workload = workload.replace("-", "_")
        for mode in MODE_LABELS:
            workload = workload.removesuffix(f"_{mode}")
        if titles.setdefault(workload, title) != title:
            raise ValueError(f"{workload} charts appear under different README workload headings")
    return titles


def case_title(case, titles):
    workload, mode, count = case.split("/")
    name = titles[workload.removeprefix("sync_")]
    rows = int(count)
    unit = "row" if rows == 1 else "rows"
    return f"{name} · {rows:,} {unit} · {MODE_LABELS[mode]}"


def figure_filename(case, transport):
    stem = case.replace("_", "-").replace("/", "-")
    return f"{stem}-{transport}.png"


def percentile(ordered, p):
    return ordered[ceil(p * len(ordered)) - 1]


def draw_ecdf(panel, driver, samples, left, right, color):
    # Requests below the visible range still count towards the cumulative percentage.
    start, end = np.searchsorted(samples, [left, right], side="right")
    times, counts = np.unique(samples[start:end], return_counts=True)
    cumulative = start + counts.cumsum()

    # Keep genuine steps and bound the approximation to less than 1/512 of the y-axis.
    levels = np.linspace(0, len(samples), 513)
    indices = np.searchsorted(cumulative, levels[(levels > start) & (levels <= end)])
    indices = np.unique(np.append(indices, len(times) - 1))
    x = np.concatenate(([left], times[indices], [right]))
    y = np.concatenate(([start], cumulative[indices], [end])) * (100 / len(samples))
    linewidth, linestyle = (0.5, "--") if driver == "libpq" else (0.55, "-")
    panel.step(x / 1000, y, where="post", color=color, linewidth=linewidth,
               linestyle=linestyle, gid=f"ecdf-{driver}")


def has_tenfold_span(distributions):
    lower = min(percentile(samples, 0.05) for samples in distributions)
    upper = max(percentile(samples, 0.95) for samples in distributions)
    return lower > 0 and upper >= 10 * lower


@dataclass
class Round:
    latencies: list[int]
    client_user_cpu_ns: int
    client_system_cpu_ns: int


@dataclass
class CpuPerQuery:
    user_ns: float
    system_ns: float

    @property
    def total_ns(self):
        return self.user_ns + self.system_ns


def uses_log_scale(driver_rounds, distributions):
    if any(samples[0] <= 0 for samples in distributions.values()):
        return False
    if not has_tenfold_span(distributions.values()):
        return False

    numbers = next(iter(driver_rounds.values())).keys()
    if len(numbers) < MIN_ROUNDS:
        return False

    wide = sum(
        has_tenfold_span([sorted(rounds[number].latencies) for rounds in driver_rounds.values()])
        for number in numbers
    )
    return wide * 2 > len(numbers)


class Plot:
    def __init__(self, title, driver_rounds):
        self.title = title
        self.distributions = {}
        self.percentiles = {}
        self.cpu_per_query = {}
        for driver, rounds in driver_rounds.items():
            samples = sorted(value for r in rounds.values() for value in r.latencies)
            self.distributions[driver] = samples
            self.percentiles[driver] = median(samples), percentile(samples, 0.95)
            cpu = CpuPerQuery(
                sum(r.client_user_cpu_ns for r in rounds.values()) / len(samples),
                sum(r.client_system_cpu_ns for r in rounds.values()) / len(samples),
            )
            if cpu.total_ns == 0:
                raise ValueError(f"{title}: client CPU time below clock resolution, increase --samples")
            self.cpu_per_query[driver] = cpu
        self.log_scale = uses_log_scale(driver_rounds, self.distributions)


def draw_cpu(panel, cpu_per_query):
    drivers = sorted(cpu_per_query, key=lambda driver: cpu_per_query[driver].total_ns)
    panel.set_xlim(0, cpu_per_query[drivers[-1]].total_ns)
    panel.set_ylim(len(drivers), -0.65)
    panel.set_xticks([])
    panel.set_yticks([])
    panel.spines[:].set_visible(False)
    panel.set_xlabel("Client CPU time per query (µs)", fontsize=10)
    system_fill = {"alpha": 0.22, "linewidth": 0}
    system_line = {"linestyle": (0, (2, 1.5)), "linewidth": 1.8}
    gray = "#4c5a6d"
    system_key = (Patch(facecolor=gray, **system_fill), Line2D([], [], color=gray, **system_line))
    panel.legend([Patch(facecolor=gray), system_key], ["User", "System"],
                 loc="upper center", ncols=2, frameon=False, fontsize=9, borderaxespad=0)

    for i, driver in enumerate(drivers):
        cpu = cpu_per_query[driver]
        color = DRIVER_COLORS[driver]
        y = i + 0.68
        panel.barh(y, cpu.user_ns, height=0.24, facecolor=color)
        panel.barh(y, cpu.system_ns, left=cpu.user_ns, height=0.24, facecolor=color, **system_fill)
        panel.plot([cpu.user_ns, cpu.total_ns], [y, y], color=color, **system_line)
        panel.text(0, i + 0.45, DRIVER_LABELS[driver], fontsize=9)
        panel.text(1, i + 0.45, f"{cpu.total_ns / 1000:,.2f}", fontsize=9, ha="right",
                   transform=panel.get_yaxis_transform())


def plot_case(plot, path):
    distributions = plot.distributions
    upper = max(p95 for _, p95 in plot.percentiles.values())
    if plot.log_scale:
        lower = min(samples[0] for samples in distributions.values())
        right = upper
        left = lower * (lower / right) ** 0.04
    else:
        lower = min(percentile(samples, 0.01) for samples in distributions.values())
        margin = max((upper - lower) * 0.05, 10)
        left = max(0, lower - margin)
        right = upper + margin

    figure, (panel, cpu) = plt.subplots(
        1, 2, figsize=(9.6, 3.6), width_ratios=(2, 1), layout="constrained", gridspec_kw={"wspace": 0.08},
    )
    figure.suptitle(plot.title, x=0.02, ha="left", fontsize=14, fontweight="bold")
    if plot.log_scale:
        panel.set_xscale("log")
        panel.xaxis.set_major_locator(LogLocator(subs=(1, 2, 5)))
        panel.xaxis.set_major_formatter(FuncFormatter(lambda value, _: f"{value:g}"))
        panel.xaxis.set_minor_formatter(NullFormatter())
    panel.set_xlabel("Latency (µs, log)" if plot.log_scale else "Latency (µs)", fontsize=10)
    panel.set_ylabel("Timed requests completed", fontsize=10)
    panel.set_facecolor("#f1f4f8")
    panel.set_axisbelow(True)
    panel.grid(color="white")
    panel.spines[:].set_visible(False)
    panel.tick_params(axis="both", which="both", length=0, labelsize=9)
    panel.set_xlim(left / 1000, right / 1000)
    panel.set_ylim(0, 100)
    panel.set_yticks([0, 25, 50, 75, 100], ["0%", "25%", "50%", "75%", "100%"])
    panel.axhline(50, color="#697386", linestyle="--", linewidth=0.5)

    for driver, samples in distributions.items():
        color = DRIVER_COLORS[driver]
        draw_ecdf(panel, driver, samples, left, right, color)
        panel.plot(plot.percentiles[driver][0] / 1000, 50, marker="o", markersize=4, color=color, markeredgecolor="white",
                   zorder=3)

    draw_cpu(cpu, plot.cpu_per_query)
    figure.align_xlabels()
    figure.savefig(path, dpi=150, metadata={
        "Description": "Each step shows the share of timed requests at or below its latency. "
        "Dots mark median latency. Percentages include requests outside the visible range. "
        "Bars show mean client CPU time per query. Solid segments show user time and dashed lines show system time.",
    })
    plt.close(figure)


def read_run(path):
    metadata = json.loads(path.with_name("metadata.json").read_text())
    args = metadata["arguments"]
    suite, transport = args["suite"], args["transport"]

    # xtask records the registered cases before applying case and driver filters.
    defaults = metadata.get("default_cases")
    if not defaults:
        raise ValueError("missing case list, rerun `cargo x bench` to generate it")
    rounds = range(1, args["rounds"] + 1)
    if not rounds or args["samples"] < 1:
        raise ValueError("expected a nonempty benchmark run")
    cases = {}
    for case, drivers in defaults.items():
        if not drivers or not set(drivers) <= DRIVER_LABELS.keys():
            raise ValueError(f"missing drivers or unknown plot labels for {case}")
        cases[case] = {driver: {} for driver in DRIVER_LABELS if driver in drivers}

    def default_records(records):
        for record in records:
            if record["case"] not in cases:
                continue
            if record["transport"] != transport:
                raise ValueError(f"expected {transport} samples and round summaries")
            key = record["case"], record["driver"], int(record["round"])
            yield key, record

    pending = {
        (case, driver, number): []
        for case, drivers in cases.items() for driver in drivers for number in rounds
    }
    with path.open(newline="") as source:
        for key, row in default_records(csv.DictReader(source)):
            pending[key].append(int(row["elapsed_ns"]))

    with path.with_name("rounds.jsonl").open() as source:
        for key, record in default_records(map(json.loads, source)):
            case, driver, number = key
            samples = pending.pop(key)
            if not (len(samples) == args["samples"] == record["samples"]) or mean(samples) != record["mean_ns"]:
                raise ValueError(f"missing or inconsistent samples for {case}, {driver}, round {number}")
            user = record.get("client_user_cpu_ns")
            system = record.get("client_system_cpu_ns")
            total = record.get("client_cpu_ns")
            if any(type(t) is not int or t < 0 for t in (user, system, total)) or user + system != total:
                raise ValueError(f"missing or inconsistent CPU times for {case}, {driver}, round {number}. "
                                 "Rerun the benchmark to collect user and system CPU times")
            cases[case][driver][number] = Round(samples, user, system)
    if pending:
        case, driver, number = min(pending)
        raise ValueError(f"missing round for {case}, {driver}, round {number}")
    return suite, transport, cases


def results_table(plot):
    headers = ["Driver", "P50 (µs)", "P95 (µs)", "CPU (µs/query)", "User (µs/query)", "System (µs/query)"]
    metrics = {driver: (*values, plot.cpu_per_query[driver].total_ns) for driver, values in plot.percentiles.items()}
    fastest = tuple(map(min, zip(*metrics.values(), strict=True)))

    rows = []
    for driver in sorted(metrics, key=lambda driver: metrics[driver][0]):
        row = [DRIVER_LABELS[driver]]
        for value, baseline in zip(metrics[driver], fastest, strict=True):
            cell = f"{value / 1000:,.2f} ({value / baseline:.1%})"
            row.append(f"**{cell}**" if value == baseline else cell)
        cpu = plot.cpu_per_query[driver]
        row.extend([f"{cpu.user_ns / 1000:,.2f}", f"{cpu.system_ns / 1000:,.2f}"])
        rows.append(row)

    widths = [max(map(len, column)) for column in zip(headers, *rows, strict=True)]
    separator = ["-" * widths[0]]
    separator.extend("-" * (width - 1) + ":" for width in widths[1:])
    return "".join(
        "| " + " | ".join(cell.ljust(width) for cell, width in zip(row, widths, strict=True)) + " |\n"
        for row in (headers, separator, *rows)
    )


def refresh_readme(path, tables):
    pending = set(tables)

    def replace_table(match):
        chart = Path(match["chart"])
        if chart.parent != Path("plots") or chart.name not in tables:
            return match[0]
        if chart.name not in pending:
            raise ValueError(f"duplicate table in {path} for {chart}")
        pending.remove(chart.name)
        return match["image"] + tables[chart.name]

    document = re.sub(
        rf"(?P<image>{FIGURE_LINK}\n\n)(?:\|[^\n]*\|\n)+",
        replace_table, path.read_text(), flags=re.MULTILINE,
    )
    if pending:
        raise ValueError(f"no table in {path} for charts {', '.join(sorted(pending))}")
    return document


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "samples", nargs="*", type=Path, help="samples.csv files from complete runs (default: the latest run)",
    )
    args = parser.parse_args()

    if not args.samples:
        latest = RESULTS / "latest"
        try:
            run_name = latest.read_text(encoding="utf-8").strip()
        except FileNotFoundError:
            parser.error(f"no latest benchmark result at {latest}. Run `cargo x bench` first")
        except (OSError, UnicodeError) as error:
            parser.error(f"could not read the latest benchmark result at {latest}: {error}")
        if not run_name or Path(run_name).name != run_name or run_name == "..":
            parser.error(f"{latest} must contain a benchmark result directory name")

        run = RESULTS / run_name
        if not run.is_dir():
            parser.error(f"latest benchmark result directory is missing: {run}")
        samples = run / "samples.csv"
        if not samples.is_file():
            parser.error(f"latest benchmark result has no samples.csv at {samples}")
        args.samples = [samples]

    titles = readme_titles(REPORTS["queries", "tcp"].read_text())
    runs = set()
    plots = {}
    reports = {}
    for path in args.samples:
        try:
            suite, transport, cases = read_run(path)
            report = REPORTS[suite, transport]
        except (KeyError, OSError, TypeError, ValueError) as error:
            parser.error(f"{path}: expected a complete benchmark run ({error})")
        if (suite, transport) in runs:
            parser.error(f"provide only one {suite} run over {transport}")
        runs.add((suite, transport))

        tables = reports.setdefault(report, {})
        for case, drivers in cases.items():
            title = f"{case_title(case, titles)} · {RUNTIME_LABELS[suite]} · {TRANSPORT_NAMES[transport]}"
            filename = figure_filename(case, transport)
            plot = Plot(title, drivers)
            plots[filename] = plot
            tables[filename] = results_table(plot)

    updated = {path: refresh_readme(path, tables) for path, tables in reports.items()}
    PLOTS.mkdir(exist_ok=True)
    with matplotlib.rc_context({"path.simplify": False}):
        for filename, plot in plots.items():
            plot_case(plot, PLOTS / filename)
    for path, document in updated.items():
        path.write_text(document)


if __name__ == "__main__":
    main()
