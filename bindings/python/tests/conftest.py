"""Options and fixtures shared by all tests."""

import pytest
from hypothesis import HealthCheck, settings
from ids_schemas import Schemas, download_schemas


def pytest_addoption(parser: pytest.Parser) -> None:
    parser.addoption(
        "--examples",
        type=int,
        default=100,
        help="generated documents per test and version (default: 100)",
    )


def pytest_configure(config: pytest.Config) -> None:
    # By default, Hypothesis repeats the same documents in every CI run. New ones
    # find more errors over time. The printed blob reproduces a failure elsewhere.
    settings.register_profile(
        "ids",
        max_examples=config.getoption("examples"),
        derandomize=False,
        print_blob=True,
        deadline=None,
        suppress_health_check=[HealthCheck.too_slow, HealthCheck.data_too_large],
    )
    settings.load_profile("ids")


@pytest.hookimpl(tryfirst=True)
def pytest_sessionstart(session: pytest.Session) -> None:
    # The tests run in several processes. This one starts the others.
    if not hasattr(session.config, "workerinput"):
        download_schemas(session.config.cache.mkdir("ids-schemas"))


@pytest.fixture(scope="session")
def schemas(pytestconfig: pytest.Config) -> Schemas:
    return Schemas(pytestconfig.cache.mkdir("ids-schemas"))
