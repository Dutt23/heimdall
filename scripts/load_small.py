#!/usr/bin/env python3
"""Load small dataset only"""
import sys
sys.path.append('scripts')
from benchmark import benchmark_small

if __name__ == "__main__":
    benchmark_small()
    print("✅ Small dataset loaded")
