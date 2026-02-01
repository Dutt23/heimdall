#!/usr/bin/env python3
"""Load large dataset only (no query)"""
import sys
sys.path.append('scripts')
from benchmark import benchmark_large

if __name__ == "__main__":
    # Load data without running the query (much faster!)
    benchmark_large(skip_query=True)
