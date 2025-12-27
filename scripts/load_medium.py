#!/usr/bin/env python3
"""Load medium dataset only"""
import sys
sys.path.append('scripts')
from benchmark import benchmark_medium

if __name__ == "__main__":
    benchmark_medium()
    print("✅ Medium dataset loaded")
