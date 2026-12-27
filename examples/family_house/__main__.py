"""The requirements for a model of a family house: every step, in the order in which it
happens.
"""

import inspect
import shutil

import architect_linden
import client_max
from check import EXPECTED, check
from files import OUTPUT

STORY = (
    client_max.write_requirements,
    client_max.split_by_milestone,
    architect_linden.repair_ventilation,
    architect_linden.merge,
    architect_linden.list_properties,
    architect_linden.convert_for_brise,
)


def main() -> None:
    """Runs all steps and checks the files."""
    shutil.rmtree(OUTPUT, ignore_errors=True)
    for step in STORY:
        print(f"\n{inspect.getdoc(step)}\n")
        step()
    check()
    print(f"\nAll {len(EXPECTED)} files are valid by the schemas of buildingSMART.")


if __name__ == "__main__":
    main()
