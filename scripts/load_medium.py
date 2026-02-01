#!/usr/bin/env python3
"""Load medium dataset only (no query)"""
import sys
sys.path.append('scripts')
from benchmark import benchmark_medium

if __name__ == "__main__":
    # Load data without running the query (much faster!)
    benchmark_medium(skip_query=True)
