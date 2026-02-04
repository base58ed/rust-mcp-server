#!/bin/bash
# Smoke test script for Rust MCP Server
# Tests all endpoints and MCP protocol functionality

set -e

# Configuration
BASE_URL="${BASE_URL:-http://localhost:8181}"
TIMEOUT=10

# Colors
GREEN='\033[0;32m'
RED='\033[0;31m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# Counters
PASSED=0
FAILED=0
SKIPPED=0

# Test result functions
pass() {
    echo -e "${GREEN}✓ PASS${NC}: $1"
    ((PASSED++))
}

fail() {
    echo -e "${RED}✗ FAIL${NC}: $1"
    ((FAILED++))
}

skip() {
    echo -e "${YELLOW}○ SKIP${NC}: $1"
    ((SKIPPED++))
}

info() {
    echo -e "${BLUE}ℹ INFO${NC}: $1"
}

# HTTP request helper
http_get() {
    curl -s -w "\n%{http_code}" --max-time $TIMEOUT "$1" 2>/dev/null
}

http_post() {
    curl -s -w "\n%{http_code}" --max-time $TIMEOUT \
        -X POST \
        -H "Content-Type: application/json" \
        -H "Accept: application/json" \
        ${3:+-H "Mcp-Session-Id: $3"} \
        -d "$2" \
        "$1" 2>/dev/null
}

# Extract HTTP code from response
get_http_code() {
    echo "$1" | tail -n1
}

# Extract body from response
get_body() {
    echo "$1" | sed '$d'
}

echo ""
echo "=========================================="
echo "   Rust MCP Server Smoke Tests"
echo "=========================================="
echo ""
info "Target: $BASE_URL"
echo ""

# ===========================================
# Health Endpoint Tests
# ===========================================
echo "--- Health Endpoints ---"

# Test /health
response=$(http_get "$BASE_URL/health")
code=$(get_http_code "$response")
if [ "$code" = "200" ]; then
    pass "/health returns 200"
else
    fail "/health returned $code (expected 200)"
fi

# Test /health/live
response=$(http_get "$BASE_URL/health/live")
code=$(get_http_code "$response")
if [ "$code" = "200" ]; then
    pass "/health/live returns 200"
else
    fail "/health/live returned $code (expected 200)"
fi

# Test /health/ready
response=$(http_get "$BASE_URL/health/ready")
code=$(get_http_code "$response")
if [ "$code" = "200" ]; then
    pass "/health/ready returns 200"
else
    fail "/health/ready returned $code (expected 200)"
fi

# Test /health/started
response=$(http_get "$BASE_URL/health/started")
code=$(get_http_code "$response")
if [ "$code" = "200" ]; then
    pass "/health/started returns 200"
else
    fail "/health/started returned $code (expected 200)"
fi

echo ""

# ===========================================
# Metrics Endpoint Test
# ===========================================
echo "--- Metrics Endpoint ---"

response=$(http_get "$BASE_URL/metrics")
code=$(get_http_code "$response")
body=$(get_body "$response")

if [ "$code" = "200" ]; then
    pass "/metrics returns 200"

    # Check for expected metrics
    if echo "$body" | grep -q "mcp_tool_calls_total"; then
        pass "/metrics contains mcp_tool_calls_total"
    else
        fail "/metrics missing mcp_tool_calls_total"
    fi

    if echo "$body" | grep -q "mcp_tool_duration_seconds"; then
        pass "/metrics contains mcp_tool_duration_seconds"
    else
        fail "/metrics missing mcp_tool_duration_seconds"
    fi
else
    fail "/metrics returned $code (expected 200)"
fi

echo ""

# ===========================================
# MCP Protocol Tests
# ===========================================
echo "--- MCP Protocol Tests ---"

# Test 1: MCP Initialize (creates session)
init_request='{
    "jsonrpc": "2.0",
    "id": 1,
    "method": "initialize",
    "params": {
        "protocolVersion": "2024-11-05",
        "capabilities": {},
        "clientInfo": {
            "name": "smoke-test",
            "version": "1.0.0"
        }
    }
}'

response=$(http_post "$BASE_URL/mcp" "$init_request")
code=$(get_http_code "$response")
body=$(get_body "$response")

if [ "$code" = "200" ]; then
    pass "MCP initialize returns 200"

    # Extract session ID from response header (if using sessions)
    # For streamable HTTP, we get session from response
    if echo "$body" | grep -q "protocolVersion"; then
        pass "MCP initialize returns protocol version"
    else
        fail "MCP initialize missing protocol version in response"
    fi

    if echo "$body" | grep -q "serverInfo"; then
        pass "MCP initialize returns server info"
    else
        fail "MCP initialize missing server info"
    fi
else
    fail "MCP initialize returned $code (expected 200)"
fi

echo ""

# Test 2: MCP tools/list
echo "--- MCP Tools ---"

tools_request='{
    "jsonrpc": "2.0",
    "id": 2,
    "method": "tools/list",
    "params": {}
}'

response=$(http_post "$BASE_URL/mcp" "$tools_request")
code=$(get_http_code "$response")
body=$(get_body "$response")

if [ "$code" = "200" ]; then
    pass "MCP tools/list returns 200"

    # Check for expected tools
    if echo "$body" | grep -q "get_current_weather"; then
        pass "tools/list contains get_current_weather"
    else
        fail "tools/list missing get_current_weather"
    fi

    if echo "$body" | grep -q "get_forecast"; then
        pass "tools/list contains get_forecast"
    else
        fail "tools/list missing get_forecast"
    fi

    if echo "$body" | grep -q "search_locations"; then
        pass "tools/list contains search_locations"
    else
        fail "tools/list missing search_locations"
    fi
else
    fail "MCP tools/list returned $code (expected 200)"
fi

echo ""

# Test 3: MCP prompts/list
echo "--- MCP Prompts ---"

prompts_request='{
    "jsonrpc": "2.0",
    "id": 3,
    "method": "prompts/list",
    "params": {}
}'

response=$(http_post "$BASE_URL/mcp" "$prompts_request")
code=$(get_http_code "$response")
body=$(get_body "$response")

if [ "$code" = "200" ]; then
    pass "MCP prompts/list returns 200"

    if echo "$body" | grep -q "code_review"; then
        pass "prompts/list contains code_review"
    else
        fail "prompts/list missing code_review"
    fi
else
    fail "MCP prompts/list returned $code (expected 200)"
fi

echo ""

# Test 4: MCP resources/list
echo "--- MCP Resources ---"

resources_request='{
    "jsonrpc": "2.0",
    "id": 4,
    "method": "resources/list",
    "params": {}
}'

response=$(http_post "$BASE_URL/mcp" "$resources_request")
code=$(get_http_code "$response")
body=$(get_body "$response")

if [ "$code" = "200" ]; then
    pass "MCP resources/list returns 200"

    if echo "$body" | grep -q "config://server-info"; then
        pass "resources/list contains config://server-info"
    else
        fail "resources/list missing config://server-info"
    fi
else
    fail "MCP resources/list returned $code (expected 200)"
fi

echo ""

# ===========================================
# Tool Validation Tests
# ===========================================
echo "--- Tool Validation ---"

# Test: Empty city should return validation error
validation_request='{
    "jsonrpc": "2.0",
    "id": 5,
    "method": "tools/call",
    "params": {
        "name": "get_current_weather",
        "arguments": {
            "city": ""
        }
    }
}'

response=$(http_post "$BASE_URL/mcp" "$validation_request")
code=$(get_http_code "$response")
body=$(get_body "$response")

if [ "$code" = "200" ]; then
    # Check for error in response (JSON-RPC error or tool error)
    if echo "$body" | grep -qi "error\|empty\|required\|invalid"; then
        pass "Empty city validation returns error"
    else
        fail "Empty city validation did not return expected error"
    fi
else
    # Non-200 could also indicate validation failure
    pass "Empty city validation rejected (HTTP $code)"
fi

echo ""

# ===========================================
# CORS Test
# ===========================================
echo "--- CORS ---"

cors_response=$(curl -s -w "\n%{http_code}" --max-time $TIMEOUT \
    -X OPTIONS \
    -H "Origin: https://example.com" \
    -H "Access-Control-Request-Method: POST" \
    "$BASE_URL/mcp" 2>/dev/null)
cors_code=$(get_http_code "$cors_response")

if [ "$cors_code" = "200" ]; then
    pass "CORS preflight returns 200"
else
    fail "CORS preflight returned $cors_code (expected 200)"
fi

echo ""

# ===========================================
# Summary
# ===========================================
echo "=========================================="
echo "   Test Summary"
echo "=========================================="
echo ""
echo -e "  ${GREEN}Passed${NC}:  $PASSED"
echo -e "  ${RED}Failed${NC}:  $FAILED"
echo -e "  ${YELLOW}Skipped${NC}: $SKIPPED"
echo ""

TOTAL=$((PASSED + FAILED))
if [ $TOTAL -gt 0 ]; then
    PERCENT=$((PASSED * 100 / TOTAL))
    echo "  Success Rate: $PERCENT%"
fi

echo ""

if [ $FAILED -gt 0 ]; then
    echo -e "${RED}Some tests failed!${NC}"
    exit 1
else
    echo -e "${GREEN}All tests passed!${NC}"
    exit 0
fi
