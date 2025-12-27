#!/usr/bin/env python3
"""Load large dataset only"""
import sys
sys.path.append('scripts')
from benchmark import benchmark_large

if __name__ == "__main__":
    benchmark_large()
    print("✅ Large dataset loaded")
