# /// script
# requires-python = "==3.15.*"
# dependencies = ["matplotlib==3.11.2", "numpy==2.5.5"]
# ///

"""Plot empirical cumulative latency distributions and refresh their Markdown tables."""

import argparse
import csv
import json
import re
from collections import defaultdict
from itertools import chain
from math import ceil, log
from pathlib import Path
from statistics import mean, median

import matplotlib
import numpy as np

matplotlib.use("Agg")
from matplotlib import pyplot as plt
from matplotlib.ticker import FuncFormatter, LogLocator, NullFormatter

RESULTS = Path(__file__).resolve().parent / "results"
README = RESULTS.parent / "README.md"
RUNTIME_DRIVERS = {
    "tokio": ("fast-postgres", "zero-postgres", "xitca-postgres", "tokio-postgres", "diesel-async", "sqlx"),
    "sync": ("fast-postgres-blocking", "zero-postgres-sync", "xitca-postgres-sync", "postgres", "diesel", "libpq"),
}
RUNTIME_LABELS = {"tokio": "Tokio", "sync": "Sync"}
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
RETIRED_DRIVERS = {"smol-local", "smol-config-connect", "sqlx-smol"}
FIGURE_LINK = r"^!\[[^\n]*\]\((?P<chart>[^\n()]+\.png)\)"
MIN_ROUNDS = 6


def readme_cases(readme):
    titles = {}
    cases = set()
    headings_and_figures = rf"^### (?P<title>.+)$|{FIGURE_LINK}"
    for match in re.finditer(headings_and_figures, readme, re.MULTILINE):
        if match["title"]:
            title = match["title"]
            continue

        chart = Path(match["chart"])
        if chart.parent != Path("plots"):
            continue
        workload, count, _ = chart.stem.rsplit("-", 2)
        workload = workload.replace("-", "_")
        cases.add(f"{workload}/{count}")
        if titles.setdefault(workload, title) != title:
            raise ValueError(f"{workload} charts appear under different README workload headings")
    return titles, cases


def case_title(case, titles):
    workload, count = case.split("/", 1)
    name = titles[workload]
    rows = int(count)
    unit = "row" if rows == 1 else "rows"
    return f"{name} · {rows:,} {unit}"


def figure_filename(case, transport):
    stem = case.replace("_", "-").replace("/", "-")
    return f"{stem}-{transport}.png"


def percentile(ordered, p):
    return ordered[ceil(p * len(ordered)) - 1]


def runtime_groups(drivers):
    unknown = set(drivers).difference(*RUNTIME_DRIVERS.values())
    if unknown:
        raise ValueError(f"no runtime group for {', '.join(sorted(unknown))}")
    for runtime, order in RUNTIME_DRIVERS.items():
        group = {driver: drivers[driver] for driver in order if driver in drivers}
        if group:
            yield runtime, group


def draw_ecdf(panel, driver, samples, left, right, color):
    visible_count = np.searchsorted(samples, right, side="right")
    visible = samples[:visible_count]
    times, counts = np.unique(visible, return_counts=True)
    cumulative = counts.cumsum()

    # Keep genuine steps and bound the approximation to less than 1/512 of the y-axis.
    levels = np.linspace(0, len(samples), 513)
    indices = np.searchsorted(cumulative, levels[levels <= visible_count])
    indices = np.unique(np.append(indices, len(times) - 1))
    x = np.concatenate(([left], times[indices], [right]))
    y = np.concatenate(([0], cumulative[indices], [visible_count])) * (100 / len(samples))
    linewidth, linestyle = (0.5, "--") if driver == "libpq" else (0.55, "-")
    panel.step(x / 1000, y, where="post", label=DRIVER_LABELS[driver], color=color, linewidth=linewidth,
               linestyle=linestyle, gid=f"ecdf-{driver}")


def filter_outliers(rounds):
    if len(rounds) < MIN_ROUNDS or any(not values or min(values) <= 0 for values in rounds.values()):
        return rounds

    log_maxima = {number: log(max(values)) for number, values in rounds.items()}
    center = median(log_maxima.values())
    mad = median(abs(value - center) for value in log_maxima.values())
    if mad == 0:
        return rounds

    cutoff = center + 3.5 * mad / 0.67448975
    filtered = rounds.copy()
    for number, values in rounds.items():
        if log_maxima[number] > cutoff:
            filtered[number] = [value for value in values if log(value) <= cutoff]
    return filtered


def has_tenfold_span(distributions):
    lower = min(percentile(samples, 0.05) for samples in distributions)
    upper = max(percentile(samples, 0.95) for samples in distributions)
    return lower > 0 and upper >= 10 * lower


def uses_log_scale(driver_rounds, distributions):
    if any(samples[0] <= 0 for samples in distributions.values()):
        return False
    if not has_tenfold_span(distributions.values()):
        return False

    matched = set.intersection(*(
        {number for number, samples in rounds.items() if samples}
        for rounds in driver_rounds.values()
    ))
    if len(matched) < MIN_ROUNDS:
        return False

    wide = sum(
        has_tenfold_span([sorted(rounds[number]) for rounds in driver_rounds.values()])
        for number in matched
    )
    return wide * 2 > len(matched)


def plot_case(case, transport, title, driver_rounds, p50s, output):
    distributions = {
        driver: np.sort(np.concatenate(list(rounds.values()))) for driver, rounds in driver_rounds.items()
    }
    lower = min(samples[0] for samples in distributions.values())
    upper = max(percentile(samples, 0.95) for samples in distributions.values())
    right = max(upper, 1)
    log_scale = uses_log_scale(driver_rounds, distributions)
    if log_scale:
        left = lower * (lower / right) ** 0.04
    else:
        margin = max((upper - lower) * 0.04, 10)
        left = max(0, lower - margin)
        center = median(p50s[driver] for driver in distributions)
        min_span = 0.5 * center
        if right - left < min_span:
            half_span = max(min_span / 2, center - left, right - center)
            left = max(0, center - half_span)
            right = center + half_span

    figure, panel = plt.subplots(
        figsize=(9.6, 3.6), layout="constrained",
    )
    figure.suptitle(title, x=0.02, ha="left", fontsize=14, fontweight="bold")
    if log_scale:
        panel.set_xscale("log")
        panel.xaxis.set_major_locator(LogLocator(subs=(1, 2, 5)))
        panel.xaxis.set_major_formatter(FuncFormatter(lambda value, _: f"{value:g}"))
        panel.xaxis.set_minor_formatter(NullFormatter())
    panel.set_xlabel("Latency (µs, log)" if log_scale else "Latency (µs)", fontsize=10)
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
        color = DRIVER_COLORS.get(driver, "#475569")
        draw_ecdf(panel, driver, samples, left, right, color)
        panel.plot(p50s[driver] / 1000, 50, marker="o", markersize=4, color=color, markeredgecolor="white",
                   zorder=3)

    figure.legend(loc="outside lower center", ncols=3, frameon=False, fontsize=9)
    filename = figure_filename(case, transport)
    figure.savefig(output / filename, dpi=150, metadata={
        "Description": "Each step shows the share of retained requests at or below its latency. "
        "Dots mark median latency. Each percentage includes requests beyond the right edge.",
    })
    plt.close(figure)


def read_samples(paths, selected):
    cases = defaultdict(lambda: defaultdict(lambda: defaultdict(list)))
    round_sources = {}
    for index, path in enumerate(paths):
        with path.open(newline="") as source:
            for row in csv.DictReader(source):
                case, transport, driver = row["case"], row["transport"], row["driver"]
                if not selected(case, transport, driver):
                    continue
                number = int(row["round"])
                first = round_sources.setdefault((case, transport, driver, number), index)
                if first != index:
                    raise ValueError(
                        f"duplicate samples for {case} over {transport}, {driver} round {number} "
                        f"in {paths[first]} and {path}"
                    )
                cases[case, transport][driver][number].append(int(row["elapsed_ns"]))
    return cases


def read_rounds(paths, selected):
    cases = defaultdict(lambda: defaultdict(dict))
    for path in paths:
        with path.open() as source:
            for line in source:
                record = json.loads(line)
                case, transport, driver = record["case"], record["transport"], record["driver"]
                if not selected(case, transport, driver):
                    continue
                rounds = cases[case, transport][driver]
                number = record["round"]
                if number in rounds:
                    raise ValueError(f"duplicate benchmark round in {path}: {record}")
                rounds[number] = record
    return cases


def latency_table(drivers, p50s, samples):
    percentiles = {}
    for driver in drivers:
        ordered = sorted(chain.from_iterable(samples[driver].values()))
        percentiles[driver] = (p50s[driver], percentile(ordered, .95))
    fastest = tuple(map(min, zip(*percentiles.values(), strict=True)))

    headers = ["Driver", "P50 (µs)", "P95 (µs)"]

    driver_order = sorted(
        drivers,
        key=lambda driver: (driver not in {"fast-postgres", "fast-postgres-blocking"}, percentiles[driver]),
    )
    rows = []
    for driver in driver_order:
        row = [DRIVER_LABELS[driver]]
        for value, baseline in zip(percentiles[driver], fastest, strict=True):
            cell = f"{value / 1000:,.2f} ({value / baseline:.1%})"
            row.append(f"**{cell}**" if value == baseline else cell)
        rows.append(row)

    widths = [max(map(len, column)) for column in zip(headers, *rows, strict=True)]
    separator = ["-" * widths[0], *("-" * (width - 1) + ":" for width in widths[1:])]
    return "".join(
        "| " + " | ".join(cell.ljust(width) for cell, width in zip(row, widths, strict=True)) + " |\n"
        for row in (headers, separator, *rows)
    )


def validate_rounds(samples, latency):
    if samples.keys() != latency.keys():
        raise ValueError("CSV samples and latency rounds must cover the same cases and transports")

    for key, drivers in samples.items():
        case, transport = key
        times = latency[key]
        if drivers.keys() != times.keys():
            raise ValueError(f"{case} over {transport}: samples and rounds must cover the same drivers")
        for driver, rounds in drivers.items():
            if rounds.keys() != times[driver].keys() or any(
                len(values) != times[driver][number]["samples"] or mean(values) != times[driver][number]["mean_ns"]
                for number, values in rounds.items()
            ):
                raise ValueError(f"{case} over {transport}: {driver} CSV samples do not match latency rounds")


def readme_tables(latency, p50s, samples):
    tables = {}
    for (case, transport), drivers in latency.items():
        for _, group in runtime_groups(drivers):
            filename = figure_filename(case, transport)
            tables[filename] = latency_table(group, p50s[case, transport], samples[case, transport])
    return tables


def refresh_readme(path, output, tables):
    output_path = output.resolve()

    def replace_table(match):
        chart = (path.parent / match["chart"]).resolve()
        if chart.parent != output_path or chart.name not in tables:
            return match[0]
        return match["image"] + tables.pop(chart.name)

    return re.sub(
        rf"(?P<image>{FIGURE_LINK}\n\n)(?:\|[^\n]*\|\n)+",
        replace_table, path.read_text(), flags=re.MULTILINE,
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("samples", nargs="*", type=Path, help="samples.csv files (default: the latest run)")
    parser.add_argument("--output", type=Path, help="directory for PNG plots (required with explicit CSV files)")
    parser.add_argument(
        "--readme", action="append", type=Path, default=[],
        help="refresh tables below figures in this Markdown document (repeat for multiple documents)",
    )
    parser.add_argument("--case", action="append", default=[], help="regex matched against workload/row-count")
    parser.add_argument("--transport", choices=TRANSPORT_NAMES, help="select a transport")
    parser.add_argument("--runtime", choices=RUNTIME_DRIVERS, help="select a runtime")
    args = parser.parse_args()

    if args.samples:
        if args.output is None:
            parser.error("--output is required when specifying CSV files")
    else:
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
        args.output = args.output or run / "plots"

    try:
        patterns = [re.compile(pattern) for pattern in args.case]
    except re.error as error:
        parser.error(f"invalid --case regex: {error}")

    titles, published_cases = readme_cases(README.read_text())

    def selected(case, transport, driver):
        return (
            case.split("/", 1)[0] in titles
            and (not args.readme or case in published_cases)
            and driver not in RETIRED_DRIVERS
            and (not args.transport or transport == args.transport)
            and (not args.runtime or driver in RUNTIME_DRIVERS[args.runtime])
            and (not patterns or any(pattern.fullmatch(case) for pattern in patterns))
        )

    cases = read_samples(args.samples, selected)
    if not cases:
        if patterns or args.transport or args.runtime:
            parser.error("no latency samples match the requested case, transport, and runtime filters")
        parser.error("the CSV files contain no latency samples for supported benchmark cases")

    if args.readme:
        latency = read_rounds((path.with_name("rounds.jsonl") for path in args.samples), selected)
        validate_rounds(cases, latency)

    p50s = {}
    for (case, transport), drivers in sorted(cases.items()):
        medians = p50s[case, transport] = {}
        for driver, rounds in sorted(drivers.items()):
            filtered = filter_outliers(rounds)
            total = sum(map(len, rounds.values()))
            excluded = total - sum(map(len, filtered.values()))
            if excluded:
                print(f"{case} over {transport}, {driver}: excluded {excluded} of {total} latency samples")
            drivers[driver] = filtered
            medians[driver] = median(chain.from_iterable(filtered.values()))

    if args.readme:
        tables = readme_tables(latency, p50s, cases)
        updated = {path: refresh_readme(path, args.output, tables) for path in dict.fromkeys(args.readme)}
        if tables:
            documents = ", ".join(map(str, updated))
            raise ValueError(f"no table in {documents} for charts {', '.join(sorted(tables))}")

    args.output.mkdir(parents=True, exist_ok=True)
    with matplotlib.rc_context({"path.simplify": False}):
        for (case, transport), drivers in cases.items():
            for runtime, rounds in runtime_groups(drivers):
                transport_name = TRANSPORT_NAMES.get(transport, transport)
                title = f"{case_title(case, titles)} · {RUNTIME_LABELS[runtime]} · {transport_name}"
                plot_case(case, transport, title, rounds, p50s[case, transport], args.output)
    if args.readme:
        for path, document in updated.items():
            path.write_text(document)


if __name__ == "__main__":
    main()
