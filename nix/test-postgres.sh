fixture=$(mktemp -d /tmp/tinypg.XXXXXXXX)
data=$fixture/data
cleanup() {
    if [[ -f $data/postmaster.pid ]]; then
        pg_ctl -D "$data" -m fast -w stop
    fi
    rm -rf "$fixture"
}
trap cleanup EXIT

initdb -D "$data" --username=postgres --no-locale --encoding=UTF8 --auth=trust --no-sync
cat > "$data/pg_hba.conf" <<'EOF'
local all all trust
host fixture_db fixture_scram 127.0.0.1/32 scram-sha-256
host fixture_db,fixture_latin1 fixture_user 127.0.0.1/32 trust
EOF

cp tests/fixtures/tls/server.crt "$data/server.crt"
install -m 600 tests/fixtures/tls/server.key "$data/server.key"

port=$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
pg_ctl -D "$data" -o "-h 127.0.0.1 -p $port -k $fixture -c ssl=on" -w start
unset PGHOSTADDR PGSERVICE
psql -X -v ON_ERROR_STOP=1 -h "$fixture" -p "$port" -U postgres -d postgres <<'SQL'
CREATE ROLE fixture_user LOGIN;
CREATE ROLE fixture_scram LOGIN PASSWORD 'fixture-password';
CREATE DATABASE fixture_db;
CREATE DATABASE fixture_latin1 TEMPLATE template0 ENCODING 'LATIN1';
SQL

export TINYPG_TEST_PORT=$port
export TINYPG_TEST_UNIX=$fixture
cargo test --locked --all-features -- --include-ignored
