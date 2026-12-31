# /// script
# requires-python = "==3.15.*"
# dependencies = ["matplotlib==3.11.2", "numpy==2.5.5"]
# ///

"""Generate Stream and Collect reports and plots for each benchmark run."""

import argparse
import csv
import json
from dataclasses import dataclass
from math import ceil
from pathlib import Path
from statistics import median

import matplotlib
import numpy as np

matplotlib.use("Agg")
from matplotlib import pyplot as plt
from matplotlib.font_manager import FontProperties
from matplotlib.lines import Line2D
from matplotlib.patches import Patch
from matplotlib.textpath import TextToPath
from matplotlib.ticker import FuncFormatter, LogLocator, MaxNLocator, NullFormatter

BENCHES = Path(__file__).resolve().parent
RESULTS = BENCHES / "results"
PLOTS = BENCHES / "plots"
RUNTIME_LABELS = {"queries": "Tokio", "sync": "Sync"}
MODE_LABELS = {"stream": "Stream", "collect": "Collect"}
DRIVER_LABELS = {
    "tinypg": "tinypg",
    "zero-postgres": "zero-postgres",
    "xitca-postgres": "xitca-postgres",
    "tokio-postgres": "tokio-postgres",
    "diesel-async": "diesel-async",
    "sqlx": "SQLx",
    "tinypg-blocking": "tinypg",
    "zero-postgres-sync": "zero-postgres",
    "xitca-postgres-sync": "xitca-postgres",
    "postgres": "postgres",
    "diesel": "diesel",
    "libpq": "libpq",
}
# Rust allocation counts exclude allocations made inside libpq.
LIBPQ_DRIVERS = {"diesel", "libpq"}
DRIVER_COLORS = {
    "tinypg": "#006bc4",
    "zero-postgres": "#087d64",
    "xitca-postgres": "#6a42a5",
    "tokio-postgres": "#a94608",
    "diesel-async": "#4c5a6d",
    "sqlx": "#a62f54",
    "tinypg-blocking": "#006bc4",
    "zero-postgres-sync": "#087d64",
    "xitca-postgres-sync": "#6a42a5",
    "postgres": "#a94608",
    "diesel": "#4c5a6d",
    "libpq": "#826400",
}
TRANSPORT_NAMES = {"tcp": "TCP", "unix": "Unix socket"}
WORKLOADS = {
    "mixed_rows": "Mixed Rows",
    "double_mixed_rows": "Double Mixed Rows",
    "wide_text": "4 KiB text",
}
MIN_ROUNDS = 6


def row_label(count):
    unit = "row" if count == 1 else "rows"
    return f"{count:,} {unit}"


def figure_filename(suite, workload, mode, count, transport):
    prefix = "sync-" if suite == "sync" else ""
    return f"{prefix}{workload.replace('_', '-')}-{mode}-{count}-{transport}.png"


def costs_filename(filename):
    return f"{Path(filename).stem}-costs.png"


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
    panel.step(x / 1000, y, where="post", color=color, linewidth=1.25, label=DRIVER_LABELS[driver],
               linestyle="--" if driver == "libpq" else "-", gid=f"ecdf-{driver}")


def has_tenfold_span(distributions):
    lower = min(percentile(samples, 0.05) for samples in distributions)
    upper = max(percentile(samples, 0.95) for samples in distributions)
    return lower > 0 and upper >= 10 * lower


@dataclass
class Round:
    latencies: list[int]
    client_cpu_ns: int
    client_user_cpu_ns: int | None
    client_instructions: int | None
    client_allocations: int | None
    client_requested_bytes: int | None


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
        self.cpu_us = {}
        self.user_cpu_us = {}
        self.instructions = {}
        self.allocations = {}
        self.requested_bytes = {}
        for driver, rounds in driver_rounds.items():
            samples = sorted(value for r in rounds.values() for value in r.latencies)
            self.distributions[driver] = samples
            self.percentiles[driver] = median(samples), percentile(samples, 0.95)
            self.cpu_us[driver] = sum(r.client_cpu_ns for r in rounds.values()) / len(samples) / 1000
            if self.cpu_us[driver] == 0:
                raise ValueError(f"{title}: client CPU time below clock resolution, increase --samples")
            user_times = [r.client_user_cpu_ns for r in rounds.values()]
            if None not in user_times:
                self.user_cpu_us[driver] = sum(user_times) / len(samples) / 1000
            counts = [r.client_instructions for r in rounds.values()]
            self.instructions[driver] = None if None in counts else sum(counts) / len(samples)
            if driver not in LIBPQ_DRIVERS:
                self.allocations[driver] = sum(r.client_allocations for r in rounds.values()) / len(samples)
                self.requested_bytes[driver] = sum(r.client_requested_bytes for r in rounds.values()) / len(samples)
        self.drivers = sorted(self.percentiles, key=lambda driver: self.percentiles[driver][0])
        self.log_scale = uses_log_scale(driver_rounds, self.distributions)


def cost_metrics(plot):
    return [
        (plot.cpu_us, "Total CPU (µs/query)", "CPU (µs)", ",.2f"),
        (plot.instructions, "Instructions/query", "Instructions", ",.0f"),
        (plot.allocations, "Rust allocations/query", "Allocations", ",.2f"),
        (plot.requested_bytes, "Requested bytes/query", "Bytes requested", "bytes"),
    ]


def cost_parts(value, number_format):
    if value is None:
        return "N/A", ""
    if number_format in ("bytes", "instructions"):
        if number_format == "bytes":
            base, units = 1024, ("B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB")
        else:
            base, units = 1000, ("", "k", "M", "G", "T", "P", "E")
        for unit in units:
            if value < base:
                break
            value /= base
        amount = "<0.01" if 0 < value < 0.01 else f"{value:.2f}".rstrip("0").rstrip(".")
        return amount, unit
    amount = "<0.01" if 0 < value < 0.01 else format(value, number_format)
    return amount, ""


def format_cost(value, number_format):
    amount, unit = cost_parts(value, number_format)
    return f"{amount} {unit}" if number_format == "bytes" and unit else amount + unit


def draw_bars(panel, drivers, values, label, number_format, user_cpu_us=None):
    maximum = max((value for value in values.values() if value is not None), default=0)
    panel.set_title(label, loc="left", fontsize=12, fontweight="bold", pad=10)
    panel.set_xlim(0, maximum or 1)
    panel.set_ylim(len(drivers) - 0.5, -0.5)
    panel.set_yticks(range(len(drivers)), [DRIVER_LABELS[d] for d in drivers])
    panel.tick_params(axis="both", length=0, labelsize=9, pad=6)
    panel.set_axisbelow(True)
    panel.grid(axis="x", color="#dce2eb")
    panel.spines[:].set_visible(False)
    if maximum:
        panel.xaxis.set_major_locator(MaxNLocator(nbins=3, integer=maximum >= 5))
        panel.xaxis.set_major_formatter("{x:,.0f}" if maximum >= 5 else "{x:g}")
    else:
        panel.set_xticks([0])
    if number_format in ("bytes", "instructions"):
        panel.xaxis.set_major_formatter(FuncFormatter(lambda x, _: format_cost(x, number_format)))

    if user_cpu_us:
        kernel_fill = {"alpha": 0.22, "linewidth": 0}
        kernel_line = {"linestyle": (0, (2, 1.5)), "linewidth": 1.8}
        gray = "#4c5a6d"
        kernel_key = (Patch(facecolor=gray, **kernel_fill), Line2D([], [], color=gray, **kernel_line))
        panel.legend([Patch(facecolor=gray), kernel_key], ["User", "Kernel"],
                     loc="lower right", bbox_to_anchor=(1.04, 1), ncols=2, frameon=False, fontsize=9,
                     borderaxespad=1, borderpad=0, handlelength=1.6, handletextpad=0.5, columnspacing=1)

    labels = [cost_parts(values.get(driver), number_format) for driver in drivers]
    font = FontProperties(size=10)
    metrics = TextToPath()

    def width(text):
        return metrics.get_text_width_height_descent(text, font, ismath=False)[0]

    amount_right = 10 + max(width(amount) for amount, _ in labels)
    unit_right = amount_right + 3 + max(width(unit) for _, unit in labels)
    for i, driver in enumerate(drivers):
        value = values.get(driver)
        color = DRIVER_COLORS[driver]
        if user_cpu_us:
            user = user_cpu_us[driver]
            panel.barh(i, user, height=0.54, facecolor=color)
            if value > user:
                panel.barh(i, value - user, left=user, height=0.54, facecolor=color, **kernel_fill)
                panel.plot([user, value], [i, i], color=color, **kernel_line)
        elif value is not None:
            panel.barh(i, value, height=0.54, facecolor=color)
        amount, unit = labels[i]
        for text, right in ((amount, amount_right), (unit, unit_right)):
            if text:
                panel.annotate(text, (1, i), xycoords=panel.get_yaxis_transform(),
                               xytext=(right, 0), textcoords="offset points",
                               fontproperties=font, ha="right", va="center")


def plot_costs(plot, path):
    figure, panels = plt.subplots(
        2, 2, figsize=(11.2, 6.3), layout="constrained", gridspec_kw={"wspace": 0.08, "hspace": 0.14},
    )
    figure.suptitle(plot.title, x=0.02, ha="left", fontsize=14, fontweight="bold")
    for panel, (values, label, _, fmt) in zip(panels.flat, cost_metrics(plot), strict=True):
        user_cpu_us = plot.user_cpu_us if values is plot.cpu_us else None
        if values is plot.instructions:
            fmt = "instructions"
        draw_bars(panel, plot.drivers, values, label, fmt, user_cpu_us)
    figure.savefig(path, dpi=150, metadata={
        "Description": "Average client costs per query.",
    })
    plt.close(figure)


def plot_latency(plot, path):
    distributions = plot.distributions
    upper = max(p95 for _, p95 in plot.percentiles.values())
    if plot.log_scale:
        lower = min(samples[0] for samples in distributions.values())
        margin = (upper / lower) ** 0.04
        left = lower / margin
        right = upper * margin
    else:
        lower = min(percentile(samples, 0.01) for samples in distributions.values())
        margin = max((upper - lower) * 0.05, 10)
        left = max(0, lower - margin)
        right = upper + margin

    figure, panel = plt.subplots(figsize=(11.2, 4.2), layout="constrained")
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
    panel.set_yticks([0, 25, 50, 75, 95], ["0%", "25%", "50%", "75%", "95%"])
    for level in (50, 95):
        panel.axhline(level, color="#697386", linestyle="--", linewidth=0.8)

    for driver in plot.drivers:
        color = DRIVER_COLORS[driver]
        draw_ecdf(panel, driver, distributions[driver], left, right, color)
        markers = np.array(plot.percentiles[driver]) / 1000
        panel.scatter(markers, [50, 95], s=26, color=color, edgecolors="white", zorder=3)

    panel.legend(loc="lower center", bbox_to_anchor=(0.5, 1), ncols=len(plot.drivers), frameon=False, fontsize=9)
    figure.savefig(path, dpi=150, metadata={
        "Description": "Cumulative share of timed queries, including queries outside the visible latency range.",
    })
    plt.close(figure)


def read_run(path):
    legacy_drivers = {
        "fast-postgres": "tinypg",
        "fast-postgres-blocking": "tinypg-blocking",
    }
    metadata = json.loads(path.with_name("metadata.json").read_text())
    args = metadata["arguments"]
    suite, transport = args["suite"], args["transport"]

    defaults = metadata["default_cases"]
    rounds = range(1, args["rounds"] + 1)
    sample_count = args["samples"]
    if not defaults or not rounds or sample_count < 1:
        raise ValueError("expected a nonempty benchmark run")
    cases = {}
    for case, drivers in defaults.items():
        drivers = {legacy_drivers.get(driver, driver) for driver in drivers}
        if not drivers or not drivers <= DRIVER_LABELS.keys():
            raise ValueError(f"missing drivers or unknown plot labels for {case}")
        cases[case] = {driver: {} for driver in DRIVER_LABELS if driver in drivers}

    prefix = ["case", "driver", "round", "position", "started_unix_ns"]
    suffix = ["client_instructions", "client_allocations", "client_requested_bytes"]
    suffix.extend(f"elapsed_ns_{i}" for i in range(sample_count))
    positions = set()
    with path.open(newline="") as source:
        records = csv.reader(source, strict=True)

        def unsigned(value):
            if not value.isdecimal():
                raise ValueError(f"expected a nonnegative integer on line {records.line_num}, got {value!r}")
            return int(value)

        header = next(records, None)
        if header not in (
            prefix + ["client_user_cpu_ns", "client_system_cpu_ns"] + suffix,
            prefix + ["client_cpu_ns"] + suffix,
        ):
            raise ValueError("unexpected rounds.csv header")
        for row in records:
            if len(row) != len(header):
                raise ValueError(f"expected {len(header)} columns on line {records.line_num}")
            case, driver, number, position, started, *cpu, instructions, allocations, requested = row[:-sample_count]
            if case not in cases:
                continue
            driver = legacy_drivers.get(driver, driver)
            number, position = unsigned(number), unsigned(position)
            drivers = cases[case]
            if driver not in drivers or number not in rounds or number in drivers[driver]:
                raise ValueError(f"unexpected or duplicate round for {case}, {driver}, round {number}")
            if not 1 <= position <= len(drivers) or (case, number, position) in positions:
                raise ValueError(f"invalid position for {case}, {driver}, round {number}")
            positions.add((case, number, position))

            unsigned(started)
            cpu = list(map(unsigned, cpu))
            instructions = unsigned(instructions) if instructions else None
            if instructions == 0:
                raise ValueError(f"expected a positive instruction count on line {records.line_num}")
            if driver in LIBPQ_DRIVERS and not allocations and not requested:
                allocations = requested = None
            else:
                allocations, requested = unsigned(allocations), unsigned(requested)
            drivers[driver][number] = Round(
                list(map(unsigned, row[-sample_count:])),
                sum(cpu),
                cpu[0] if len(cpu) == 2 else None,
                instructions,
                allocations,
                requested,
            )

    for case, drivers in cases.items():
        for driver, measured in drivers.items():
            if len(measured) != len(rounds):
                missing = min(set(rounds) - measured.keys())
                raise ValueError(f"missing round for {case}, {driver}, round {missing}")
    return suite, transport, cases


def results_table(plot):
    costs = cost_metrics(plot)
    headers = ["Driver", "P50 (µs)", "P95 (µs)"]
    headers.extend(label for _, _, label, _ in costs)
    columns = [
        ({driver: p50 / 1000 for driver, (p50, _) in plot.percentiles.items()}, ",.2f"),
        ({driver: p95 / 1000 for driver, (_, p95) in plot.percentiles.items()}, ",.2f"),
    ]
    columns.extend((values, fmt) for values, _, _, fmt in costs)
    rows = [[DRIVER_LABELS[driver]] for driver in plot.drivers]
    for values, fmt in columns:
        baseline = min((v for v in values.values() if v is not None), default=None)
        for driver, row in zip(plot.drivers, rows, strict=True):
            value = values.get(driver)
            cell = format_cost(value, fmt)
            if value is not None and baseline:
                cell += f" ({value / baseline:.1%})"
            row.append(f"**{cell}**" if value is not None and value == baseline else cell)

    widths = [max(map(len, column)) for column in zip(headers, *rows, strict=True)]
    separator = ["-" * widths[0]]
    separator.extend("-" * (width - 1) + ":" for width in widths[1:])
    return "".join(
        "| " + " | ".join(cell.ljust(width) for cell, width in zip(row, widths, strict=True)) + " |\n"
        for row in (headers, separator, *rows)
    )


def render_reports(suite, transport, cases, plots):
    runtime = RUNTIME_LABELS[suite]
    connection = TRANSPORT_NAMES[transport]
    sections = {}
    for case, drivers in cases.items():
        key, mode, count = case.split("/")
        workload = key.removeprefix("sync_")
        rows = int(count)
        title = f"{WORKLOADS[workload]}, {row_label(rows)} ({MODE_LABELS[mode]}, {runtime}, {connection})"
        filename = figure_filename(suite, workload, mode, count, transport)
        plots[filename] = Plot(title, drivers)
        sections.setdefault((workload, mode), {})[rows] = filename

    reports = {}
    for mode, label in MODE_LABELS.items():
        report = [f"# {label} ({runtime}, {connection})\n"]
        for workload, name in WORKLOADS.items():
            report.append(f"\n## {name}\n")
            for count, filename in sorted(sections[workload, mode].items()):
                plot = plots[filename]
                report.append(f"\n### {row_label(count)}\n\n")
                report.append(f"![Latency for {plot.title}](plots/{filename})\n\n")
                report.append(f"![Client costs for {plot.title}](plots/{costs_filename(filename)})\n\n")
                report.append(results_table(plot))

        reports[BENCHES / f"{runtime.lower()}-{transport}-{mode}.md"] = "".join(report)
    return reports


def main():
    parser = argparse.ArgumentParser(
        description=__doc__,
        epilog=(
            "Run `uv run benches/plot.py` to regenerate both reports for the latest complete run. "
            "To select runs, append paths like benches/results/<run>/rounds.csv, one per suite and transport. "
            "Pass all four paths to regenerate all eight reports in benches/ and their charts in benches/plots/."
        ),
    )
    parser.add_argument(
        "rounds", nargs="*", type=Path, metavar="rounds.csv",
        help="A run covering all default cases and drivers, with metadata.json alongside rounds.csv.",
    )
    args = parser.parse_args()
    if not args.rounds:
        latest = RESULTS / "latest"
        if not latest.exists():
            parser.error("run the default suite with `cargo x bench` or provide the paths to complete rounds.csv files")
        args.rounds = [RESULTS / latest.read_text().strip() / "rounds.csv"]

    runs = {}
    plots = {}
    for path in args.rounds:
        try:
            suite, transport, cases = read_run(path)
            if (suite, transport) in runs:
                parser.error(f"provide only one {suite} run over {transport}")
            runs[suite, transport] = render_reports(suite, transport, cases, plots)
        except (csv.Error, KeyError, OSError, TypeError, ValueError) as error:
            parser.error(f"{path}: expected a complete benchmark run ({error})")

    PLOTS.mkdir(exist_ok=True)
    with matplotlib.rc_context({"path.simplify": False}):
        for filename, plot in plots.items():
            plot_latency(plot, PLOTS / filename)
            plot_costs(plot, PLOTS / costs_filename(filename))
    for reports in runs.values():
        for path, contents in reports.items():
            path.write_text(contents)


if __name__ == "__main__":
    main()
