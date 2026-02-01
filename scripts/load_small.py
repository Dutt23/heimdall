#!/usr/bin/env python3
"""Load small dataset only (no query)"""
import sys
sys.path.append('scripts')
from benchmark import benchmark_small

if __name__ == "__main__":
    # Load data without running the query (much faster!)
    benchmark_small(skip_query=True)
