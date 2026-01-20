#!/bin/bash

# MCP Inspector script for testing the server

SERVER_URL="${1:-http://localhost:8080/mcp}"

echo "Testing MCP server at $SERVER_URL"
echo "=================================="

# Check if npx is available
if ! command -v npx &> /dev/null; then
    echo "Error: npx is not installed. Please install Node.js."
    exit 1
fi

# Run MCP Inspector
npx @modelcontextprotocol/inspector --url "$SERVER_URL"
